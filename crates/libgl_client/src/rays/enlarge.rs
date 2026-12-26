//! Large pictures from small ones, with DLSS where the card has it. Not a
//! part of libgl of anyOS, the game asks for it only with `native`.

use std::ffi::c_void;
use std::ptr::null;

use forger_platform::{gl as names, gl::sharing::Sharing, window::sharing};
use forger_trace::{Parts, Quality, Step, Tracer};

use super::{shared::SOURCE, RAYS};
use crate::{constants::*, gl};

/// Where pictures are read to.
const GOAL: u32 = 0x88EB;
const PACK_ALIGNMENT: u32 = 0x0D05;
const RG: u32 = 0x8227;
const BLUE: u32 = 0x1905;
const ALPHA: u32 = 0x1906;
const HALF_FLOAT: u32 = 0x140B;

/// A picture that shall become larger.
#[derive(Clone, Copy)]
pub struct Small {
    /// Framebuffer of the finished colours.
    pub color: u32,
    /// Framebuffer of four half numbers: the way to where the point was, in
    /// points to the right and down, 1 at the eye to 0 far away, and 1 for
    /// what moves by itself.
    pub about: u32,
    pub size: [u32; 2],
    pub large: [u32; 2],
    /// 0 the same size, 1 fine, 2 fast.
    pub quality: u8,
    /// How far aside the contents are, in points to the right and down.
    pub aside: [f32; 2],
    pub fresh: bool,
    pub milliseconds: f32,
}

/// Who has to be named for it: a line for the start, and more for the page
/// about the game.
pub struct Maker {
    pub short: &'static str,
    pub about: &'static [&'static str],
}

/// The license of the kit asks for this in every version that contains it,
/// whether or not the card can use it.
pub fn enlarge_maker() -> Option<Maker> {
    let tried = || std::env::var("FORGER_DLSS").is_ok_and(|v| v == "test");
    (forger_trace::DLSS_BUILT_IN || tried()).then_some(Maker {
        short: "With NVIDIA DLSS and NVIDIA RTX\u{2122} technology",
        about: &[
            "NVIDIA DLSS, made with the NVIDIA DLSS SDK. NVIDIA RTX\u{2122}",
            "\u{a9} NVIDIA Corporation. NVIDIA and NVIDIA RTX are trademarks and/or registered trademarks of NVIDIA Corporation in the U.S. and other countries.",
        ],
    })
}

#[derive(Default)]
pub struct Enlarger {
    /// It has failed once.
    broken: bool,
    said: bool,
    buffers: Option<Buffers>,
    pub texture: u32,
    /// Window, quality and size to draw, as asked before.
    known: Vec<([u32; 2], u8, Option<[u32; 2]>)>,
    spent: f32,
    pictures: u32,
}

/// Memory of Vulkan as two buffers of OpenGL: what goes in and comes out.
struct Buffers {
    with: &'static Sharing,
    memory: [u32; 2],
    buffers: [u32; 2],
    made_for: ([u32; 2], [u32; 2], u8),
}

impl Buffers {
    fn new(parts: [(isize, u64); 2], bytes: [u64; 2], made_for: ([u32; 2], [u32; 2], u8)) -> Result<Self, String> {
        let (gl, with) = (gl(), sharing().ok_or("OpenGL does not share")?);
        while gl.get_error() != GL_NO_ERROR {}
        let mut made = Self { with, memory: [0; 2], buffers: [0; 2], made_for };
        gl.gen_buffers(2, made.buffers.as_mut_ptr());
        for i in 0..2 {
            made.memory[i] = with.memory(parts[i].0, parts[i].1);
            gl.bind_buffer(SOURCE, made.buffers[i]);
            with.buffer_storage_mem(SOURCE, bytes[i] as isize, made.memory[i], 0);
        }
        gl.bind_buffer(SOURCE, 0);
        match gl.get_error() {
            GL_NO_ERROR => Ok(made),
            e => Err(format!("OpenGL does not take the buffers, error {e:#x}")),
        }
    }
}

impl Drop for Buffers {
    fn drop(&mut self) {
        // The driver keeps them until the card is done.
        gl().delete_buffers(2, self.buffers.as_ptr());
        self.with.delete_memory_objects(2, self.memory.as_ptr());
    }
}

fn quality(number: u8) -> Quality {
    [Quality::Full, Quality::Fine, Quality::Fast][number.min(2) as usize]
}

impl Enlarger {
    fn room(&mut self, tracer: &mut Tracer, p: &Small) -> Result<(), String> {
        let wanted = (p.size, p.large, p.quality);
        if self.buffers.as_ref().is_some_and(|b| b.made_for == wanted) {
            return Ok(());
        }
        self.buffers = None;
        // Vulkan gives its memory away, so nothing may still use it.
        gl().finish();
        let handles = tracer.enlarge_room(p.size, p.large, quality(p.quality))?;
        self.buffers = Some(Buffers::new(handles, [Parts::new(p.size).size, p.large[0] as u64 * p.large[1] as u64 * 4], wanted)?);
        let gl = gl();
        if self.texture == 0 {
            gl.gen_textures(1, &mut self.texture);
        }
        gl.bind_texture(GL_TEXTURE_2D, self.texture);
        for (key, value) in [(GL_TEXTURE_MIN_FILTER, GL_LINEAR), (GL_TEXTURE_MAG_FILTER, GL_LINEAR), (GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE), (GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE)] {
            gl.tex_parameteri(GL_TEXTURE_2D, key, value as i32);
        }
        gl.tex_image_2d(GL_TEXTURE_2D, 0, names::RGBA8 as i32, p.large[0] as i32, p.large[1] as i32, 0, GL_RGBA, GL_UNSIGNED_BYTE, null());
        forger_platform::say!("pictures of {}x{} become {}x{}", p.size[0], p.size[1], p.large[0], p.large[1]);
        Ok(())
    }

    fn picture(&mut self, tracer: &mut Tracer, p: &Small) -> Result<(), String> {
        let begin = std::time::Instant::now();
        self.room(tracer, p)?;
        let b = self.buffers.as_ref().ok_or("no buffers")?;
        let gl = gl();
        let before = gl.number(names::READ_FRAMEBUFFER_BINDING) as u32;
        let parts = Parts::new(p.size);
        gl.pixel_storei(PACK_ALIGNMENT, 1);
        gl.bind_buffer(GOAL, b.buffers[0]);
        for (from, format, kind, offset) in [
            (p.color, GL_RGBA, GL_UNSIGNED_BYTE, parts.color),
            (p.about, BLUE, GL_FLOAT, parts.depth),
            (p.about, RG, HALF_FLOAT, parts.movement),
            (p.about, ALPHA, GL_UNSIGNED_BYTE, parts.alive),
        ] {
            gl.bind_framebuffer(names::READ_FRAMEBUFFER, from);
            gl.read_pixels(0, 0, p.size[0] as i32, p.size[1] as i32, format, kind, offset as usize as *mut c_void);
        }
        gl.bind_buffer(GOAL, 0);
        gl.pixel_storei(PACK_ALIGNMENT, 4);
        gl.bind_framebuffer(names::READ_FRAMEBUFFER, before);
        // This also waits for the last large picture to be read.
        b.with.wait(b.with.mark());
        tracer.enlarge(&Step { aside: p.aside, fresh: p.fresh, milliseconds: p.milliseconds })?;
        gl.bind_buffer(SOURCE, b.buffers[1]);
        gl.bind_texture(GL_TEXTURE_2D, self.texture);
        gl.tex_sub_image_2d(GL_TEXTURE_2D, 0, 0, 0, p.large[0] as i32, p.large[1] as i32, GL_RGBA, GL_UNSIGNED_BYTE, null());
        gl.bind_buffer(SOURCE, 0);
        self.pictures += 1;
        self.spent = begin.elapsed().as_secs_f32() * 1000.0 * 0.05 + self.spent * if self.pictures == 1 { 20.0 } else { 0.95 };
        if self.pictures % 600 == 60 {
            forger_platform::say!("larger pictures: {:.1} ms with waiting for the small one", self.spent);
        }
        Ok(())
    }

    pub fn close(&mut self) {
        self.buffers = None;
    }
}

/// Size to draw for a window of this size, `None` if nothing makes pictures
/// larger. FORGER_DLSS=off never does. FORGER_DLSS=test only stretches them,
/// so everything around it can be tried on any card.
pub fn enlarge_size(large: [u32; 2], number: u8) -> Option<[u32; 2]> {
    if !super::rays_available() {
        return None;
    }
    RAYS.with(|r| {
        let r = &mut *r.borrow_mut();
        let (tracer, e) = (r.tracer.as_mut()?, &mut r.enlarger);
        if e.broken || !r.shares {
            return None;
        }
        if !std::mem::replace(&mut e.said, true) {
            match std::env::var("FORGER_DLSS").as_deref() {
                Ok("off") => e.broken = true,
                Ok("test") => tracer.stretch(),
                _ => {}
            }
            if e.broken {
                return None;
            }
        }
        if let Some(k) = e.known.iter().find(|k| (k.0, k.1) == (large, number)) {
            return k.2;
        }
        let small = tracer.small(large, quality(number)).ok();
        if e.known.len() > 8 {
            e.known.remove(0);
        }
        e.known.push((large, number, small));
        small
    })
}

/// The large picture as a texture. `None` if that does not work any more.
pub fn enlarge(small: &Small) -> Option<u32> {
    RAYS.with(|r| {
        let r = &mut *r.borrow_mut();
        let (tracer, e) = (r.tracer.as_mut()?, &mut r.enlarger);
        match e.picture(tracer, small) {
            Ok(()) => Some(e.texture),
            Err(why) => {
                forger_platform::say!("no larger pictures: {why}");
                (e.broken, e.buffers) = (true, None);
                None
            }
        }
    })
}
