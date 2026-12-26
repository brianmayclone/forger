//! Follows rays of light for the picture of the game: soft shadows of the
//! sun and light that comes from the sky and from everything around.
//!
//! This uses the ray queries that are part of Vulkan, no kit of a maker of
//! graphics cards. Without a card that can do it `Tracer::open` says why.

mod device;
mod enlarge;
mod scene;

pub use enlarge::{Parts, Step};
pub use forger_dlss::{Quality, BUILT_IN as DLSS_BUILT_IN};
pub use scene::FLOATS;

use std::time::Instant;

use ash::vk;

use device::{why, Buffer, Device, Outcome, Place};
use scene::{barrier, Scene};

/// Everything about a picture. Directions have the length one.
#[derive(Clone, Copy, Default)]
pub struct View {
    pub eye: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub ahead: [f32; 3],
    /// Tangent of half the angle from top to bottom.
    pub tan: f32,
    pub aspect: f32,
    /// Towards the sun or the moon.
    pub sun: [f32; 3],
    pub sunlight: [f32; 3],
    pub sky: [f32; 3],
    pub bounce: [f32; 3],
    /// Tones of grass and leaves in this season.
    pub meadow: [f32; 4],
    pub foliage: [f32; 4],
    /// Snow and wetness.
    pub ground: [f32; 2],
    /// Places and strengths of the nearest flames, 0 for none.
    pub lamps: [[f32; 4]; 8],
    /// Wide lights with a colour: place and radius, then what they give and
    /// the size of a hoop of eight, 0 for a single one. The first with radius
    /// 0 ends the list.
    pub glows: [[[f32; 4]; 2]; 4],
}

/// Larger than the real sun, so shadows get soft within a few blocks.
const SUN_RADIUS: f32 = 0.012;
const MATERIALS: usize = 256;
/// Bytes of a point in the result.
pub const POINT: usize = 12;
/// `Frame` in the shader.
const FRAME_BYTES: usize = 512;

const STAGES: [&std::ffi::CStr; 7] = [c"trace", c"remember", c"smooth1", c"smooth2", c"smooth4", c"smooth8", c"finish"];
/// Which buffers are source and goal in each stage: see `Pictures::bind`.
const WAYS: [usize; 7] = [0, 0, 1, 0, 2, 0, 2];

/// Buffers with an entry for each point.
struct Pictures {
    width: u32,
    height: u32,
    seen: [Buffer; 2],
    memory: [Buffer; 2],
    turn: [Buffer; 2],
    /// The second one only if OpenGL reads them.
    result: [Buffer; 2],
    /// Light of some points for the processor, only with two results.
    some: Buffer,
}

/// The picture has stayed on the card.
pub struct OnCard<'a> {
    /// Which of the two buffers has it.
    pub turn: usize,
    /// Light of points spread over the picture, four half floats each.
    pub some: &'a [u8],
}

/// Points that the processor gets to see of a picture on the card.
const SOME: u64 = 499;

impl Pictures {
    fn new(device: &Device, width: u32, height: u32, share: bool) -> Outcome<Self> {
        let points = width as u64 * height as u64;
        let mut made = Vec::new();
        let storage = vk::BufferUsageFlags::STORAGE_BUFFER;
        let all = points * POINT as u64;
        let mut wanted = vec![(points * 16, storage, Place::Card); 6];
        if share {
            wanted.extend([(all, storage, Place::Shared); 2]);
            wanted.push((SOME * 8, vk::BufferUsageFlags::TRANSFER_DST, Place::Read));
        } else {
            wanted.push((all, storage, Place::Read));
        }
        for (bytes, usage, place) in wanted {
            match device.buffer(bytes, usage, place) {
                Ok(b) => made.push(b),
                Err(e) => {
                    made.into_iter().for_each(|b| device.free(b));
                    return Err(e);
                }
            }
        }
        let mut next = made.into_iter();
        let mut one = || next.next().unwrap_or_else(Buffer::none);
        Ok(Self { width, height, seen: [one(), one()], memory: [one(), one()], turn: [one(), one()], result: [one(), one()], some: one() })
    }

    /// Source and goal of a way: 0 from one to the other, 1 from the memory
    /// of this picture to the first, 2 back from the second.
    fn bind(&self, way: usize, now: usize) -> [&Buffer; 7] {
        let [a, b] = &self.turn;
        let (source, goal) = [(a, b), (&self.memory[now], a), (b, a)][way];
        let old = 1 - now;
        let result = &self.result[if self.some.size > 0 { now } else { 0 }];
        [&self.seen[now], &self.seen[old], source, goal, &self.memory[now], &self.memory[old], result]
    }

    fn release(self, device: &Device) {
        self.seen.into_iter().chain(self.memory).chain(self.turn).chain(self.result).chain([self.some]).for_each(|b| device.free(b));
    }
}

pub struct Tracer {
    device: Device,
    scene: Scene,
    pool: vk::CommandPool,
    commands: vk::CommandBuffer,
    fence: vk::Fence,
    layout: vk::DescriptorSetLayout,
    pipe_layout: vk::PipelineLayout,
    pipes: Vec<vk::Pipeline>,
    sets_pool: vk::DescriptorPool,
    sets: Vec<vk::DescriptorSet>,
    frame: Buffer,
    palette: Buffer,
    pictures: Option<Pictures>,
    /// OpenGL reads the pictures on the card.
    share: bool,
    enlarger: enlarge::Enlarger,
    old: Option<View>,
    number: u32,
    /// Milliseconds of the last pictures.
    pub cost: f32,
    /// The slowest one since somebody has set it to 0.
    pub worst: f32,
}

fn four(v: [f32; 3], w: f32) -> [f32; 4] {
    [v[0], v[1], v[2], w]
}

impl Tracer {
    /// `any` also takes a processor for a card, which is slow.
    pub fn open(any: bool) -> Outcome<Self> {
        let device = Device::open(any)?;
        // SAFETY: plain creation, all arguments live long enough. If one of
        // them fails, the device takes the others with it.
        unsafe {
            let vk = &device.vk;
            let pool = vk::CommandPoolCreateInfo::default().queue_family_index(device.family).flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
            let pool = vk.create_command_pool(&pool, None).map_err(why("commands"))?;
            let commands = vk.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1)).map_err(why("commands"))?[0];
            let fence = vk.create_fence(&vk::FenceCreateInfo::default(), None).map_err(why("fence"))?;
            let kinds = Self::kinds();
            let places: Vec<_> = kinds.iter().enumerate().map(|(i, kind)| {
                vk::DescriptorSetLayoutBinding::default().binding(i as u32).descriptor_type(*kind).descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE)
            }).collect();
            let layout = vk.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().bindings(&places), None).map_err(why("layout"))?;
            let layouts = [layout; 6];
            let pipe_layout = vk.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts[..1]), None).map_err(why("layout"))?;
            let sizes = [
                (vk::DescriptorType::ACCELERATION_STRUCTURE_KHR, 6),
                (vk::DescriptorType::UNIFORM_BUFFER, 6),
                (vk::DescriptorType::STORAGE_BUFFER, 54),
            ].map(|(kind, n)| vk::DescriptorPoolSize::default().ty(kind).descriptor_count(n));
            let sets_pool = vk.create_descriptor_pool(&vk::DescriptorPoolCreateInfo::default().max_sets(6).pool_sizes(&sizes), None).map_err(why("sets"))?;
            let sets = vk.allocate_descriptor_sets(&vk::DescriptorSetAllocateInfo::default().descriptor_pool(sets_pool).set_layouts(&layouts)).map_err(why("sets"))?;

            let code = ash::util::read_spv(&mut std::io::Cursor::new(include_bytes!(concat!(env!("OUT_DIR"), "/rays.spv")))).map_err(|e| e.to_string())?;
            let module = vk.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None).map_err(why("shader"))?;
            let wanted = STAGES.map(|name| {
                let stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(name);
                vk::ComputePipelineCreateInfo::default().stage(stage).layout(pipe_layout)
            });
            let pipes = vk.create_compute_pipelines(vk::PipelineCache::null(), &wanted, None);
            vk.destroy_shader_module(module, None);
            let pipes = pipes.map_err(|(_, e)| why("shader")(e))?;
            let frame = device.buffer(FRAME_BYTES as u64 * 2, vk::BufferUsageFlags::UNIFORM_BUFFER, Place::Upload)?;
            let palette = device.buffer(MATERIALS as u64 * 16, vk::BufferUsageFlags::STORAGE_BUFFER, Place::Upload)?;
            palette.write(0, &[[0.5f32; 4]; MATERIALS]);
            Ok(Self { scene: Scene::default(), pool, commands, fence, layout, pipe_layout, pipes, sets_pool, sets, frame, palette, pictures: None, share: false, enlarger: Default::default(), old: None, number: 0, cost: 0.0, worst: 0.0, device })
        }
    }

    fn kinds() -> [vk::DescriptorType; 11] {
        let mut kinds = [vk::DescriptorType::STORAGE_BUFFER; 11];
        kinds[0] = vk::DescriptorType::ACCELERATION_STRUCTURE_KHR;
        kinds[2] = vk::DescriptorType::UNIFORM_BUFFER;
        kinds
    }

    pub fn card(&self) -> &str {
        &self.device.name
    }

    /// Why there is no DLSS, `None` if there is.
    pub fn no_dlss(&self) -> Option<&str> {
        self.device.dlss.as_ref().err().map(String::as_str)
    }

    /// From now on pictures are only stretched, so that everything around
    /// DLSS can be tried without it.
    pub fn stretch(&mut self) {
        self.enlarger.stretch = true;
    }

    /// Size that the game draws for a window of this size, if there is a way
    /// to make its pictures larger.
    pub fn small(&self, large: [u32; 2], quality: Quality) -> Outcome<[u32; 2]> {
        if !self.share {
            return Err("nothing is shared".into());
        }
        self.enlarger.small(&self.device, large, quality)
    }

    /// Makes room for these sizes. The handles are for what goes in and what
    /// comes out, and belong to the caller, with the bytes of each.
    pub fn enlarge_room(&mut self, small: [u32; 2], large: [u32; 2], quality: Quality) -> Outcome<[(isize, u64); 2]> {
        self.enlarger.room(&mut self.device, (self.commands, self.fence), small, large, quality)
    }

    /// What goes in lies in its buffer as `Parts` says, and the large picture
    /// is in the other one when this returns.
    pub fn enlarge(&mut self, step: &Step) -> Outcome<()> {
        self.enlarger.run(&self.device, (self.commands, self.fence), step)
    }

    pub fn meshes(&self) -> usize {
        self.scene.len()
    }

    /// Triangles of the game under a number, ten numbers per corner.
    pub fn put(&mut self, id: u32, vertices: &[f32]) -> Outcome<()> {
        self.scene.put(id, vertices, false);
        Ok(())
    }

    /// Panes that let light through and dye it.
    pub fn put_glass(&mut self, id: u32, vertices: &[f32]) -> Outcome<()> {
        self.scene.put(id, vertices, true);
        Ok(())
    }

    pub fn remove(&mut self, id: u32) {
        self.scene.remove(id);
    }

    /// Mean colours of the materials, as painted.
    pub fn colours(&mut self, colours: &[[u8; 4]]) {
        let all: Vec<[f32; 4]> = colours.iter().take(MATERIALS).map(|c| c.map(|v| v as f32 / 255.0)).collect();
        self.palette.write(0, &all);
    }

    /// Start again without what older pictures knew.
    pub fn forget(&mut self) {
        self.old = None;
    }

    /// From now on pictures stay on the card, if OpenGL draws with this one
    /// as well: `cards` are the numbers it knows. False if that can not be.
    pub fn share(&mut self, cards: &[[u8; 16]]) -> bool {
        self.set_share(self.device.shares() && cards.contains(&self.device.uuid));
        self.share
    }

    fn set_share(&mut self, share: bool) {
        if std::mem::replace(&mut self.share, share) != share {
            // Every picture is waited for, so nothing uses them.
            if let Some(old) = self.pictures.take() {
                old.release(&self.device);
            }
        }
    }

    /// Which of the two shared buffers the next picture goes to.
    pub fn next_turn(&self) -> usize {
        (self.number.wrapping_add(1) & 1) as usize
    }

    /// Makes room for shared pictures of this size. The handles are for the
    /// two buffers and belong to the caller, with the bytes of each.
    pub fn handles(&mut self, width: u32, height: u32) -> Outcome<([isize; 2], u64)> {
        self.room(width, height)?;
        let [a, b] = &self.pictures.as_ref().unwrap().result;
        Ok(([self.device.handle(a)?, self.device.handle(b)?], a.room))
    }

    fn room(&mut self, width: u32, height: u32) -> Outcome<()> {
        if self.pictures.as_ref().is_none_or(|p| (p.width, p.height) != (width, height)) {
            if let Some(old) = self.pictures.take() {
                old.release(&self.device);
            }
            self.pictures = Some(Pictures::new(&self.device, width, height, self.share)?);
            self.old = None;
        }
        Ok(())
    }

    /// The same as `picture` after `share`, but it stays where it is.
    pub fn picture_on_card(&mut self, view: &View, width: u32, height: u32) -> Outcome<OnCard<'_>> {
        if !self.share {
            return Err("nothing is shared".into());
        }
        let turn = self.next_turn();
        self.trace(view, width, height)?;
        // SAFETY: mapped and that large, and written only in the next call.
        let some = unsafe { std::slice::from_raw_parts(self.pictures.as_ref().unwrap().some.mapped().cast(), SOME as usize * 8) };
        Ok(OnCard { turn, some })
    }

    /// The top row first: for each point four half floats, light from around
    /// and the share of the sun. Then for each four bytes, the share
    /// of the lamps and the colour that glass gives the sun there.
    pub fn picture(&mut self, view: &View, width: u32, height: u32) -> Outcome<&[u8]> {
        self.set_share(false);
        self.trace(view, width, height)?;
        let bytes = width as usize * height as usize * POINT;
        // SAFETY: mapped and that large, and the card writes it only within
        // the next call, which needs `self` for itself.
        Ok(unsafe { std::slice::from_raw_parts(self.pictures.as_ref().unwrap().result[0].mapped().cast(), bytes) })
    }

    fn trace(&mut self, view: &View, width: u32, height: u32) -> Outcome<()> {
        let begin = Instant::now();
        self.room(width, height)?;
        self.number = self.number.wrapping_add(1);
        let now = (self.number & 1) as usize;
        self.describe(view, width, height);
        let (vk, commands) = (&self.device.vk, self.commands);
        // SAFETY: the card has finished the last picture, `fence` told so.
        // Everything recorded here lives until it has finished this one.
        unsafe {
            let once = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
            vk.begin_command_buffer(commands, &once).map_err(why("commands"))?;
            let top = self.scene.build(&self.device, commands)?;
            let pictures = self.pictures.as_ref().unwrap();
            for way in 0..3 {
                self.connect(self.sets[now * 3 + way], top, &pictures.bind(way, now));
            }
            for (pipe, way) in self.pipes.iter().zip(WAYS) {
                vk.cmd_bind_pipeline(commands, vk::PipelineBindPoint::COMPUTE, *pipe);
                vk.cmd_bind_descriptor_sets(commands, vk::PipelineBindPoint::COMPUTE, self.pipe_layout, 0, &[self.sets[now * 3 + way]], &[]);
                vk.cmd_dispatch(commands, width.div_ceil(8), height.div_ceil(8), 1);
                barrier(&self.device, commands);
            }
            let (mut stage, mut written) = (vk::PipelineStageFlags::COMPUTE_SHADER, vk::AccessFlags::SHADER_WRITE);
            if self.share {
                use vk::{AccessFlags as A, PipelineStageFlags as S};
                let copy = [vk::MemoryBarrier::default().src_access_mask(written).dst_access_mask(A::TRANSFER_READ)];
                vk.cmd_pipeline_barrier(commands, stage, S::TRANSFER, vk::DependencyFlags::empty(), &copy, &[], &[]);
                let points = width as u64 * height as u64;
                let step = (points / SOME).max(1);
                let parts: Vec<_> = (0..SOME).map(|i| vk::BufferCopy::default().src_offset((i * step).min(points - 1) * 8).dst_offset(i * 8).size(8)).collect();
                vk.cmd_copy_buffer(commands, pictures.result[now].handle, pictures.some.handle, &parts);
                (stage, written) = (S::TRANSFER, A::TRANSFER_WRITE);
            }
            let host = [vk::MemoryBarrier::default().src_access_mask(written).dst_access_mask(vk::AccessFlags::HOST_READ)];
            vk.cmd_pipeline_barrier(commands, stage, vk::PipelineStageFlags::HOST, vk::DependencyFlags::empty(), &host, &[], &[]);
            vk.end_command_buffer(commands).map_err(why("commands"))?;
            vk.queue_submit(self.device.queue, &[vk::SubmitInfo::default().command_buffers(&[commands])], self.fence).map_err(why("start"))?;
            vk.wait_for_fences(&[self.fence], true, 10_000_000_000).map_err(why("the card does not answer"))?;
            vk.reset_fences(&[self.fence]).map_err(why("fence"))?;
        }
        self.scene.sweep(&self.device);
        self.old = Some(*view);
        let spent = begin.elapsed().as_secs_f32() * 1000.0;
        self.worst = self.worst.max(spent);
        self.cost = if self.cost == 0.0 { spent } else { self.cost * 0.95 + spent * 0.05 };
        Ok(())
    }

    fn describe(&self, view: &View, width: u32, height: u32) {
        let old = self.old.unwrap_or(View { tan: 0.0, ..*view });
        let camera = |v: &View| [four(v.eye, v.tan), four(v.right, v.aspect), four(v.up, 0.0), four(v.ahead, 0.0)];
        let glows = view.glows.iter().take_while(|g| g[0][3] > 0.0).count() as f32;
        let lamps = view.lamps.iter().take_while(|l| l[3] > 0.0).count() as u32;
        let mut all = Vec::with_capacity(FRAME_BYTES / 16);
        all.extend(camera(view));
        all.extend(camera(&old));
        all.extend([
            four(view.sun, SUN_RADIUS),
            four(view.sunlight, 0.0),
            four(view.sky, 0.0),
            four(view.bounce, 0.0),
            view.meadow,
            view.foliage,
            [view.ground[0], view.ground[1], self.scene.has_glass() as u32 as f32, glows],
            [width, height, self.number, lamps].map(f32::from_bits),
        ]);
        all.extend(view.lamps);
        all.extend(view.glows.as_flattened());
        all.resize(FRAME_BYTES / 16, [0.0; 4]);
        assert_eq!(std::mem::size_of_val(&all[..]), FRAME_BYTES);
        self.frame.write(0, &all);
    }

    unsafe fn connect(&self, set: vk::DescriptorSet, top: vk::AccelerationStructureKHR, pictures: &[&Buffer; 7]) {
        let trees = [top];
        let mut tree = vk::WriteDescriptorSetAccelerationStructureKHR::default().acceleration_structures(&trees);
        let mut buffers = vec![(1, self.scene.records.as_ref().unwrap_or(&self.palette)), (2, &self.frame), (10, &self.palette)];
        buffers.extend(pictures.iter().enumerate().map(|(i, b)| (i as u32 + 3, *b)));
        let infos: Vec<_> = buffers.iter().map(|(_, b)| {
            let range = if b.handle == self.frame.handle { FRAME_BYTES as u64 } else { vk::WHOLE_SIZE };
            [vk::DescriptorBufferInfo::default().buffer(b.handle).range(range)]
        }).collect();
        let kinds = Self::kinds();
        let mut writes: Vec<_> = buffers.iter().zip(&infos).map(|((i, _), info)| {
            vk::WriteDescriptorSet::default().dst_set(set).dst_binding(*i).descriptor_type(kinds[*i as usize]).buffer_info(info)
        }).collect();
        writes.push(vk::WriteDescriptorSet::default().dst_set(set).dst_binding(0).descriptor_type(kinds[0]).descriptor_count(1).push_next(&mut tree));
        self.device.vk.update_descriptor_sets(&writes, &[]);
    }
}

impl Drop for Tracer {
    fn drop(&mut self) {
        // SAFETY: waits first, then nothing is in use any more.
        unsafe {
            let _ = self.device.vk.device_wait_idle();
        }
        self.scene.release(&self.device);
        self.enlarger.release(&self.device);
        if let Some(p) = self.pictures.take() {
            p.release(&self.device);
        }
        for b in [&mut self.frame, &mut self.palette] {
            let gone = std::mem::replace(b, Buffer::none());
            self.device.free(gone);
        }
        // SAFETY: as above.
        unsafe {
            let vk = &self.device.vk;
            self.pipes.iter().for_each(|p| vk.destroy_pipeline(*p, None));
            vk.destroy_pipeline_layout(self.pipe_layout, None);
            vk.destroy_descriptor_pool(self.sets_pool, None);
            vk.destroy_descriptor_set_layout(self.layout, None);
            vk.destroy_fence(self.fence, None);
            vk.destroy_command_pool(self.pool, None);
        }
    }
}

#[cfg(test)]
mod tests;
