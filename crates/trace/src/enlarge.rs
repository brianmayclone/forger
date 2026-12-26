//! Large pictures from small ones. OpenGL writes the small picture, and what
//! is known about it, to a shared buffer. DLSS works with pictures, so they
//! are copied there, and the result is copied to a second buffer.

use ash::vk;
use forger_dlss::{Frame, Quality};

use crate::device::{why, Buffer, Device, Image, Outcome, Place};

/// What is special about one picture.
#[derive(Clone, Copy)]
pub struct Step {
    /// How far aside its contents are, in points, to the right and down.
    pub aside: [f32; 2],
    /// Pictures before it do not count.
    pub fresh: bool,
    pub milliseconds: f32,
}

/// Where everything lies in the buffer, top row first and without gaps.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Parts {
    /// Four bytes for each point.
    pub color: u64,
    /// A number, 1 at the eye and 0 far away.
    pub depth: u64,
    /// Two half numbers: the way to where the point was, in points.
    pub movement: u64,
    /// A byte, 255 for what moves by itself.
    pub alive: u64,
    pub size: u64,
}

impl Parts {
    pub fn new([width, height]: [u32; 2]) -> Self {
        let points = width as u64 * height as u64;
        Self { color: 0, depth: points * 4, movement: points * 8, alive: points * 12, size: (points * 13).next_multiple_of(16) }
    }
}

struct Room {
    small: [u32; 2],
    large: [u32; 2],
    quality: Quality,
    buffers: [Buffer; 2],
    /// Colour, depth, movement, what is alive, result.
    images: Vec<Image>,
}

#[derive(Default)]
pub struct Enlarger {
    pub stretch: bool,
    room: Option<Room>,
}

/// Commands and what tells that they are done.
type Work = (vk::CommandBuffer, vk::Fence);

/// Records with `record`, runs it and waits.
unsafe fn at_once(device: &Device, (commands, fence): Work, record: impl FnOnce() -> Outcome<()>) -> Outcome<()> {
    let vk = &device.vk;
    let once = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
    vk.begin_command_buffer(commands, &once).map_err(why("commands"))?;
    let recorded = record();
    vk.end_command_buffer(commands).map_err(why("commands"))?;
    recorded?;
    vk.queue_submit(device.queue, &[vk::SubmitInfo::default().command_buffers(&[commands])], fence).map_err(why("start"))?;
    vk.wait_for_fences(&[fence], true, 10_000_000_000).map_err(why("the card does not answer"))?;
    vk.reset_fences(&[fence]).map_err(why("fence"))
}

fn copy(offset: u64, [width, height]: [u32; 2]) -> [vk::BufferImageCopy; 1] {
    let layer = vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 };
    [vk::BufferImageCopy::default().buffer_offset(offset).image_subresource(layer).image_extent(vk::Extent3D { width, height, depth: 1 })]
}

impl Enlarger {
    pub fn small(&self, device: &Device, [width, height]: [u32; 2], quality: Quality) -> Outcome<[u32; 2]> {
        if quality == Quality::Full {
            return if self.stretch { Ok([width, height]) } else { device.dlss.as_ref().map(|_| [width, height]).map_err(Clone::clone) };
        }
        if self.stretch {
            let third = if quality == Quality::Fast { [1, 2] } else { [2, 3] };
            return Ok([width, height].map(|v| (v * third[0] / third[1]).max(1)));
        }
        device.dlss.as_ref().map_err(Clone::clone)?.size([width, height], quality)
    }

    pub fn room(&mut self, device: &mut Device, work: Work, small: [u32; 2], large: [u32; 2], quality: Quality) -> Outcome<[(isize, u64); 2]> {
        self.release(device);
        use vk::{Format as F, ImageUsageFlags as U};
        let mut room = Room { small, large, quality, buffers: [Buffer::none(), Buffer::none()], images: Vec::new() };
        let made = (|| {
            for (i, bytes) in [Parts::new(small).size, large[0] as u64 * large[1] as u64 * 4].into_iter().enumerate() {
                room.buffers[i] = device.buffer(bytes, vk::BufferUsageFlags::empty(), Place::Shared)?;
            }
            for format in [F::R8G8B8A8_UNORM, F::R32_SFLOAT, F::R16G16_SFLOAT, F::R8_UNORM] {
                room.images.push(device.picture(format, small, U::TRANSFER_DST | U::TRANSFER_SRC)?);
            }
            room.images.push(device.picture(F::R8G8B8A8_UNORM, large, U::STORAGE | U::TRANSFER_SRC | U::TRANSFER_DST)?);
            Ok(())
        })();
        let sizes = [room.buffers[0].room, room.buffers[1].room];
        self.room = Some(room);
        made.and_then(|_| self.prepare(device, work)).and_then(|_| {
            let buffers = &self.room.as_ref().unwrap().buffers;
            // The first handle would be lost if the second one fails, which
            // only happens when everything else fails, too.
            Ok([(device.handle(&buffers[0])?, sizes[0]), (device.handle(&buffers[1])?, sizes[1])])
        }).inspect_err(|_| self.release(device))
    }

    fn prepare(&self, device: &mut Device, work: Work) -> Outcome<()> {
        let room = self.room.as_ref().unwrap();
        if self.stretch {
            return Ok(());
        }
        let mut dlss = std::mem::replace(&mut device.dlss, Err("DLSS is being prepared".into()))?;
        // SAFETY: every picture is waited for, so the card is idle.
        let made = unsafe { at_once(device, work, || dlss.make(work.0, room.small, room.large, room.quality)) };
        device.dlss = Ok(dlss);
        made
    }

    pub fn run(&self, device: &Device, work: Work, step: &Step) -> Outcome<()> {
        use vk::{AccessFlags as A, ImageLayout as L, PipelineStageFlags as S};
        let room = self.room.as_ref().ok_or("no room for pictures")?;
        let parts = Parts::new(room.small);
        let (vk, commands) = (&device.vk, work.0);
        let (inputs, output) = room.images.split_at(4);
        let output = &output[0].about;
        let turn = |image: vk::Image, from: (L, A), to: (L, A)| {
            vk::ImageMemoryBarrier::default()
                .image(image)
                .old_layout(from.0)
                .new_layout(to.0)
                .src_access_mask(from.1)
                .dst_access_mask(to.1)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .subresource_range(Image::ALL)
        };
        let nothing = (L::UNDEFINED, A::empty());
        let filled = (L::TRANSFER_DST_OPTIMAL, A::TRANSFER_WRITE);
        let source = (L::TRANSFER_SRC_OPTIMAL, A::TRANSFER_READ);
        // While it works: how the small ones are read, how the large one is
        // written, and in which stage.
        let (read, written, stage) = if self.stretch {
            (source, filled, S::TRANSFER)
        } else {
            ((L::SHADER_READ_ONLY_OPTIMAL, A::SHADER_READ), (L::GENERAL, A::SHADER_READ | A::SHADER_WRITE), S::COMPUTE_SHADER)
        };
        let wait = |from: S, to: S, images: &[vk::ImageMemoryBarrier]| {
            // SAFETY: as below.
            unsafe { vk.cmd_pipeline_barrier(commands, from, to, vk::DependencyFlags::empty(), &[], &[], images) }
        };
        // SAFETY: OpenGL has finished what it wrote, and everything recorded
        // here lives until the card is done with it.
        unsafe {
            at_once(device, work, || {
                wait(S::TOP_OF_PIPE, S::TRANSFER, &[0, 1, 2, 3].map(|i| turn(inputs[i].about.image, nothing, filled)));
                for (image, offset) in inputs.iter().zip([parts.color, parts.depth, parts.movement, parts.alive]) {
                    vk.cmd_copy_buffer_to_image(commands, room.buffers[0].handle, image.about.image, filled.0, &copy(offset, room.small));
                }
                let mut ready = [0, 1, 2, 3].map(|i| turn(inputs[i].about.image, filled, read)).to_vec();
                ready.push(turn(output.image, nothing, written));
                wait(S::TRANSFER, stage, &ready);
                if self.stretch {
                    let corner = |[w, h]: [u32; 2]| [vk::Offset3D::default(), vk::Offset3D { x: w as i32, y: h as i32, z: 1 }];
                    let layer = copy(0, room.small)[0].image_subresource;
                    let whole = vk::ImageBlit::default().src_subresource(layer).dst_subresource(layer).src_offsets(corner(room.small)).dst_offsets(corner(room.large));
                    vk.cmd_blit_image(commands, inputs[0].about.image, read.0, output.image, written.0, &[whole], vk::Filter::LINEAR);
                } else {
                    let frame = Frame {
                        color: inputs[0].about,
                        depth: inputs[1].about,
                        movement: inputs[2].about,
                        alive: inputs[3].about,
                        result: *output,
                        aside: step.aside,
                        fresh: step.fresh,
                        milliseconds: step.milliseconds,
                    };
                    device.dlss.as_ref().map_err(Clone::clone)?.run(commands, &frame)?;
                }
                wait(stage, S::TRANSFER, &[turn(output.image, written, source)]);
                vk.cmd_copy_image_to_buffer(commands, output.image, source.0, room.buffers[1].handle, &copy(0, room.large));
                Ok(())
            })
        }
    }

    /// The card is idle.
    pub fn release(&mut self, device: &Device) {
        if let Some(room) = self.room.take() {
            room.buffers.into_iter().for_each(|b| device.free(b));
            room.images.into_iter().for_each(|i| device.free_picture(i));
        }
    }
}
