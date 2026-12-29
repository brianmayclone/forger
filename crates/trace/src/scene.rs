//! The geometry of the game as the card wants it for rays: a tree of boxes
//! per mesh, one tree over all of them, and what is needed to colour a hit.

use std::collections::BTreeMap;

use ash::vk;

use crate::device::{why, Buffer, Device, Outcome, Place};

/// Numbers per vertex of the game: place, texture, light, normal, leaf.
pub const FLOATS: usize = 10;
/// Bytes the shader reads per triangle.
const RECORD: u64 = 16;
/// Records of a mesh begin at multiples of this. A card numbers meshes with 24
/// bits only, and the land around the player has more triangles than that.
const STEP: u32 = 16;
const FIRST_ROOM: u32 = 1 << 20;
/// Triangles for one picture, so none takes much longer than the others while
/// a world loads. One more mesh always fits.
const AT_ONCE: usize = 120_000;
/// Trees begin at multiples of this many bytes.
const GRAIN: u64 = 256;
/// Bytes of the pieces of memory that trees share.
const BLOCK: u64 = 16 << 20;

/// Where a tree lies.
enum Home {
    Own(Buffer),
    /// Number of the block, begin and length in grains.
    Shared(usize, u32, u32),
}

/// Memory for many trees. A driver takes its time for every new piece.
#[derive(Default)]
struct Blocks(Vec<(Buffer, Slots)>);

impl Blocks {
    fn take(&mut self, device: &Device, bytes: u64) -> Outcome<Home> {
        let len = bytes.div_ceil(GRAIN) as u32;
        for (i, (_, slots)) in self.0.iter_mut().enumerate() {
            if let Some(at) = slots.take(len) {
                return Ok(Home::Shared(i, at, len));
            }
        }
        let size = BLOCK.max(len as u64 * GRAIN);
        let new = device.buffer(size, vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR, Place::Card)?;
        let mut slots = Slots::default();
        slots.give(0, (size / GRAIN) as u32);
        let at = slots.take(len).ok_or("no room for a tree")?;
        self.0.push((new, slots));
        Ok(Home::Shared(self.0.len() - 1, at, len))
    }

    fn give(&mut self, device: &Device, home: Home) {
        match home {
            Home::Own(memory) => device.free(memory),
            Home::Shared(block, at, len) => self.0[block].1.give(at, len),
        }
    }
}

struct Mesh {
    tree: vk::AccelerationStructureKHR,
    home: Home,
    address: u64,
    /// First record and how many there is room for.
    slot: (u32, u32),
    glass: bool,
}

/// Geometry on its way to the card.
struct Coming {
    id: u32,
    corners: Vec<[f32; 3]>,
    records: Vec<[u32; 4]>,
    glass: bool,
}

#[derive(Default)]
pub struct Scene {
    meshes: BTreeMap<u32, Mesh>,
    coming: Vec<Coming>,
    gone: Vec<Mesh>,
    used: Vec<Buffer>,
    free: Slots,
    blocks: Blocks,
    /// Corners and records of the meshes that come with the next picture.
    upload: Option<Buffer>,
    pub records: Option<Buffer>,
    outgrown: Option<Buffer>,
    scratch: Option<Buffer>,
    instances: Option<Buffer>,
    top: Option<(vk::AccelerationStructureKHR, Buffer, u32)>,
}

/// Free pieces of the buffer of records, as begin and length.
#[derive(Default)]
struct Slots(BTreeMap<u32, u32>);

impl Slots {
    fn take(&mut self, len: u32) -> Option<u32> {
        let (&at, &room) = self.0.iter().find(|(_, room)| **room >= len)?;
        self.0.remove(&at);
        if room > len {
            self.0.insert(at + len, room - len);
        }
        Some(at)
    }

    fn give(&mut self, mut at: u32, mut len: u32) {
        if let Some((&before, &room)) = self.0.range(..at).next_back() {
            if before + room == at {
                self.0.remove(&before);
                (at, len) = (before, room + len);
            }
        }
        if let Some(room) = self.0.remove(&(at + len)) {
            len += room;
        }
        self.0.insert(at, len);
    }
}

fn pack_normal(n: [f32; 3]) -> u32 {
    let sum = (n[0].abs() + n[1].abs() + n[2].abs()).max(1e-6);
    let (mut x, mut y) = (n[0] / sum, n[1] / sum);
    if n[2] < 0.0 {
        (x, y) = ((1.0 - y.abs()) * 1f32.copysign(x), (1.0 - x.abs()) * 1f32.copysign(y));
    }
    let part = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32;
    part(y) << 16 | part(x)
}

/// Glass has only a colour. As in the shaders of the game its number is the
/// length of the normal.
fn pane(t: &[f32]) -> [u32; 4] {
    let kind = (t[6] * t[6] + t[7] * t[7] + t[8] * t[8]).sqrt();
    [0, 0, 0, (kind - 0.5).clamp(0.0, 3.0) as u32]
}

/// What the shader has to know about a triangle.
fn record(t: &[f32]) -> [u32; 4] {
    let corner = |i: usize| &t[i * FLOATS..][..FLOATS];
    let normal = |i: usize| pack_normal([corner(i)[6], corner(i)[7], corner(i)[8]]);
    let first = corner(0);
    let mean = |k: usize| (corner(0)[k] + corner(1)[k] + corner(2)[k]) / 3.0;
    // Texture places are cells of a table of 16 by 8. The middle is never on
    // the border between two of them. Below zero they stand for themselves.
    let (u, v) = if first[3] < 0.0 { (-mean(3), mean(4)) } else { (first[3], first[4]) };
    let cell = ((u * 16.0).clamp(0.0, 15.0) as u32) + ((v * 8.0).clamp(0.0, 15.0) as u32) * 16;
    let leaf = (mean(9).clamp(0.0, 1.0) * 255.0) as u32;
    let light = (mean(5).clamp(0.0, 3.9) * 64.0) as u32;
    [normal(0), normal(1), normal(2), cell | leaf << 8 | light << 16]
}

fn geometry(corners: u64, count: u32) -> vk::AccelerationStructureGeometryKHR<'static> {
    let triangles = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
        .vertex_format(vk::Format::R32G32B32_SFLOAT)
        .vertex_data(vk::DeviceOrHostAddressConstKHR { device_address: corners })
        .vertex_stride(12)
        .max_vertex((count * 3).saturating_sub(1))
        .index_type(vk::IndexType::NONE_KHR);
    vk::AccelerationStructureGeometryKHR::default()
        .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
        .geometry(vk::AccelerationStructureGeometryDataKHR { triangles })
        .flags(vk::GeometryFlagsKHR::OPAQUE)
}

impl Scene {
    /// New or changed triangles, `FLOATS` numbers per corner. What was there
    /// stays until they have come.
    pub fn put(&mut self, id: u32, vertices: &[f32], glass: bool) {
        let count = vertices.len() / (3 * FLOATS);
        if count == 0 {
            return self.remove(id);
        }
        let vertices = &vertices[..count * 3 * FLOATS];
        let corners = vertices.chunks_exact(FLOATS).map(|v| [v[0], v[1], v[2]]).collect();
        let records = vertices.chunks_exact(3 * FLOATS).map(if glass { pane } else { record }).collect();
        let new = Coming { id, corners, records, glass };
        // Keeps its place in the queue, or what always moves would never come.
        match self.coming.iter_mut().find(|c| c.id == id) {
            Some(old) => *old = new,
            None => self.coming.push(new),
        }
    }

    pub fn remove(&mut self, id: u32) {
        self.coming.retain(|c| c.id != id);
        self.gone.extend(self.meshes.remove(&id));
    }

    pub fn has_glass(&self) -> bool {
        self.meshes.values().any(|m| m.glass) || self.coming.iter().any(|c| c.glass)
    }

    pub fn len(&self) -> usize {
        self.meshes.len() + self.coming.len()
    }

    /// Frees what the last picture still needed. The card has to be done.
    pub fn sweep(&mut self, device: &Device) {
        for mesh in std::mem::take(&mut self.gone) {
            self.free.give(mesh.slot.0, mesh.slot.1);
            // SAFETY: the card is done with it.
            unsafe { device.accel.destroy_acceleration_structure(mesh.tree, None) };
            self.blocks.give(device, mesh.home);
        }
        self.used.drain(..).chain(self.outgrown.take()).for_each(|b| device.free(b));
    }

    fn slot(&mut self, device: &Device, commands: vk::CommandBuffer, len: u32) -> Outcome<u32> {
        if let Some(at) = self.free.take(len) {
            return Ok(at);
        }
        let old = self.records.as_ref().map_or(0, |b| (b.size / RECORD) as u32);
        let room = (old * 2).max(old + len).max(FIRST_ROOM);
        // The shader finds its mesh with 24 bits, in steps.
        if room > STEP << 24 {
            return Err("too many triangles".into());
        }
        let usage = vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST;
        let new = device.buffer(room as u64 * RECORD, usage, Place::Card)?;
        if let Some(before) = self.records.take() {
            let all = [vk::BufferCopy::default().size(before.size)];
            // SAFETY: both live until the card is done, see `sweep`.
            unsafe { device.vk.cmd_copy_buffer(commands, before.handle, new.handle, &all) };
            barrier(device, commands);
            match self.outgrown.replace(before) {
                None => {}
                Some(older) => self.used.push(older),
            }
        }
        self.records = Some(new);
        self.free.give(old, room - old);
        self.free.take(len).ok_or("no room for triangles".into())
    }

    /// Records everything needed before rays can start.
    pub fn build(&mut self, device: &Device, commands: vk::CommandBuffer) -> Outcome<vk::AccelerationStructureKHR> {
        // What changes goes before what is new.
        self.coming.sort_by_key(|c| !self.meshes.contains_key(&c.id));
        let mut sum = 0;
        let now = self.coming.iter().take_while(|c| {
            sum += c.records.len();
            sum - c.records.len() < AT_ONCE
        }).count();
        let coming: Vec<_> = self.coming.drain(..now).collect();
        let bytes = coming.iter().map(|c| c.records.len() as u64 * (36 + RECORD)).sum::<u64>();
        if self.upload.as_ref().is_none_or(|b| b.size < bytes) {
            self.used.extend(self.upload.take());
            let usage = vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR | vk::BufferUsageFlags::TRANSFER_SRC;
            self.upload = Some(device.buffer(bytes * 3 / 2, usage, Place::Upload)?);
        }
        let (upload, start) = self.upload.as_ref().map(|b| (b.handle, b.address)).unwrap_or_default();
        let mut plans = Vec::new();
        let mut from = 0;
        for coming in coming {
            let count = coming.records.len() as u32;
            let (corners, records) = (from, from + count as u64 * 36);
            from = records + count as u64 * RECORD;
            if let Some(there) = &self.upload {
                there.write(corners, &coming.corners);
                there.write(records, &coming.records);
            }
            let shape = [geometry(start + corners, count)];
            let sizes = tree_sizes(device, vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL, &shape, count);
            let room = count.next_multiple_of(STEP);
            let at = self.slot(device, commands, room)?;
            let home = self.blocks.take(device, sizes.acceleration_structure_size)?;
            let Home::Shared(block, grain, _) = home else { return Err("a tree without a block".into()) };
            let tree = new_tree(device, vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL, &self.blocks.0[block].0, grain as u64 * GRAIN, sizes.acceleration_structure_size)?;
            let to = self.records.as_ref().map(|b| b.handle).unwrap_or_default();
            let copy = [vk::BufferCopy::default().src_offset(records).dst_offset(at as u64 * RECORD).size(count as u64 * RECORD)];
            // SAFETY: buffers live until the card is done.
            let address = unsafe {
                device.vk.cmd_copy_buffer(commands, upload, to, &copy);
                device.accel.get_acceleration_structure_device_address(&vk::AccelerationStructureDeviceAddressInfoKHR::default().acceleration_structure(tree))
            };
            self.gone.extend(self.meshes.insert(coming.id, Mesh { tree, home, address, slot: (at, room), glass: coming.glass }));
            plans.push((tree, shape, count, sizes.build_scratch_size.next_multiple_of(device.scratch_step)));
        }

        let instances: Vec<_> = self.meshes.values().map(|m| vk::AccelerationStructureInstanceKHR {
            transform: vk::TransformMatrixKHR { matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0] },
            instance_custom_index_and_mask: vk::Packed24_8::new(m.slot.0 / STEP, if m.glass { 2 } else { 1 }),
            instance_shader_binding_table_record_offset_and_flags: vk::Packed24_8::new(0, 0),
            acceleration_structure_reference: vk::AccelerationStructureReferenceKHR { device_handle: m.address },
        }).collect();
        let count = instances.len() as u32;
        let bytes = std::mem::size_of_val(&instances[..]) as u64;
        if self.instances.as_ref().is_none_or(|b| b.size < bytes) {
            self.used.extend(self.instances.take());
            self.instances = Some(device.buffer(bytes * 2, vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR, Place::Upload)?);
        }
        let list = self.instances.as_ref().unwrap();
        list.write(0, &instances);
        let data = vk::AccelerationStructureGeometryInstancesDataKHR::default().data(vk::DeviceOrHostAddressConstKHR { device_address: list.address });
        let all = [vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::INSTANCES)
            .geometry(vk::AccelerationStructureGeometryDataKHR { instances: data })];
        if self.top.as_ref().is_none_or(|t| t.2 < count) {
            if let Some((tree, memory, _)) = self.top.take() {
                self.gone.push(Mesh { tree, home: Home::Own(memory), address: 0, slot: (0, 0), glass: false });
            }
            let room = (count * 2).max(64);
            let sizes = tree_sizes(device, vk::AccelerationStructureTypeKHR::TOP_LEVEL, &all, room);
            let size = sizes.acceleration_structure_size;
            let memory = device.buffer(size, vk::BufferUsageFlags::ACCELERATION_STRUCTURE_STORAGE_KHR, Place::Card)?;
            let tree = match new_tree(device, vk::AccelerationStructureTypeKHR::TOP_LEVEL, &memory, 0, size) {
                Ok(tree) => tree,
                Err(e) => {
                    device.free(memory);
                    return Err(e);
                }
            };
            self.top = Some((tree, memory, room));
        }
        let top = self.top.as_ref().unwrap().0;
        let top_scratch = tree_sizes(device, vk::AccelerationStructureTypeKHR::TOP_LEVEL, &all, count).build_scratch_size;

        // The top one is built after the others and may use the same place.
        let scratch = plans.iter().map(|p| p.3).sum::<u64>().max(top_scratch) + device.scratch_step;
        if self.scratch.as_ref().is_none_or(|b| b.size < scratch) {
            self.used.extend(self.scratch.take());
            self.scratch = Some(device.buffer(scratch * 3 / 2, vk::BufferUsageFlags::STORAGE_BUFFER, Place::Card)?);
        }
        let start = self.scratch.as_ref().unwrap().address.next_multiple_of(device.scratch_step);
        let mut at = start;
        barrier(device, commands);
        for (tree, shape, count, size) in &plans {
            build_tree(device, commands, vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL, *tree, shape, *count, at);
            at += size;
        }
        barrier(device, commands);
        build_tree(device, commands, vk::AccelerationStructureTypeKHR::TOP_LEVEL, top, &all, count, start);
        barrier(device, commands);
        Ok(top)
    }

    pub fn release(&mut self, device: &Device) {
        let ids: Vec<u32> = self.meshes.keys().copied().chain(self.coming.iter().map(|c| c.id)).collect();
        ids.into_iter().for_each(|id| self.remove(id));
        if let Some((tree, memory, _)) = self.top.take() {
            self.gone.push(Mesh { tree, home: Home::Own(memory), address: 0, slot: (0, 0), glass: false });
        }
        self.used.extend([self.records.take(), self.upload.take(), self.scratch.take(), self.instances.take()].into_iter().flatten());
        self.sweep(device);
        self.blocks.0.drain(..).for_each(|(b, _)| device.free(b));
    }
}

/// Everything before is finished and visible for everything after.
pub fn barrier(device: &Device, commands: vk::CommandBuffer) {
    let stages = vk::PipelineStageFlags::ALL_COMMANDS;
    let all = [vk::MemoryBarrier::default().src_access_mask(vk::AccessFlags::MEMORY_WRITE).dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)];
    // SAFETY: `commands` is being recorded.
    unsafe { device.vk.cmd_pipeline_barrier(commands, stages, stages, vk::DependencyFlags::empty(), &all, &[], &[]) };
}

fn plan<'a>(kind: vk::AccelerationStructureTypeKHR, shape: &'a [vk::AccelerationStructureGeometryKHR<'a>]) -> vk::AccelerationStructureBuildGeometryInfoKHR<'a> {
    vk::AccelerationStructureBuildGeometryInfoKHR::default()
        .ty(kind)
        .flags(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE)
        .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
        .geometries(shape)
}

fn tree_sizes(device: &Device, kind: vk::AccelerationStructureTypeKHR, shape: &[vk::AccelerationStructureGeometryKHR], count: u32) -> vk::AccelerationStructureBuildSizesInfoKHR<'static> {
    let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();
    // SAFETY: only asks.
    unsafe { device.accel.get_acceleration_structure_build_sizes(vk::AccelerationStructureBuildTypeKHR::DEVICE, &plan(kind, shape), &[count], &mut sizes) };
    sizes
}

fn new_tree(device: &Device, kind: vk::AccelerationStructureTypeKHR, memory: &Buffer, at: u64, size: u64) -> Outcome<vk::AccelerationStructureKHR> {
    let wanted = vk::AccelerationStructureCreateInfoKHR::default().buffer(memory.handle).offset(at).size(size).ty(kind);
    // SAFETY: the buffer has room for it there and lives longer.
    unsafe { device.accel.create_acceleration_structure(&wanted, None) }.map_err(why("tree"))
}

fn build_tree(device: &Device, commands: vk::CommandBuffer, kind: vk::AccelerationStructureTypeKHR, tree: vk::AccelerationStructureKHR, shape: &[vk::AccelerationStructureGeometryKHR], count: u32, scratch: u64) {
    let info = plan(kind, shape).dst_acceleration_structure(tree).scratch_data(vk::DeviceOrHostAddressKHR { device_address: scratch });
    let range = [vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(count)];
    // SAFETY: sizes come from `tree_sizes`, all buffers live until the card is done.
    unsafe { device.accel.cmd_build_acceleration_structures(commands, &[info], &[&range]) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_join_again() {
        let mut slots = Slots::default();
        slots.give(0, 100);
        let (a, b, c) = (slots.take(30).unwrap(), slots.take(30).unwrap(), slots.take(40).unwrap());
        assert!(slots.take(1).is_none());
        slots.give(b, 30);
        slots.give(a, 30);
        slots.give(c, 40);
        assert_eq!(slots.take(100), Some(0));
    }

    #[test]
    fn records_know_the_material() {
        let corner = |u: f32, v: f32| [0.0, 0.0, 0.0, u, v, 1.0, 0.0, 1.0, 0.0, 0.0];
        let flat: Vec<f32> = [corner(3.5 / 16.0, 2.5 / 8.0); 3].concat();
        assert_eq!(record(&flat)[3], 2 * 16 + 3 | 64 << 16);
        assert_eq!(record(&flat)[0], 32767 << 16);
    }
}
