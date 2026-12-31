//! Light that follows rays, for cards that can. The game hands over what it
//! draws and gets two textures of the size of the picture, see `forger_trace`.
//! Not a part of libgl of anyOS, the game asks for it only with `native`.

mod about;
mod enlarge;
mod shared;

use std::cell::RefCell;

pub use about::{Maker, Small};
pub use enlarge::{enlarge, enlarge_maker, enlarge_size};
pub use forger_trace::View as RayView;
use forger_trace::{Tracer, FLOATS};

use crate::{constants::*, gl};
use shared::Shared;

const RGBA16F: i32 = 0x881A;
const HALF_FLOAT: u32 = 0x140B;

#[derive(Default)]
struct Rays {
    asked: bool,
    tracer: Option<Tracer>,
    /// Pictures stay on the card. Tried once.
    shares: bool,
    shared: Option<Shared>,
    enlarger: enlarge::Enlarger,
    textures: [u32; 2],
    size: (u32, u32),
    pictures: u32,
}

thread_local! {
    static RAYS: RefCell<Rays> = RefCell::default();
}

fn with<T>(work: impl FnOnce(&mut Tracer) -> Result<T, String>) -> Option<T> {
    RAYS.with(|r| {
        let r = &mut *r.borrow_mut();
        match work(r.tracer.as_mut()?) {
            Ok(done) => Some(done),
            Err(e) => {
                forger_platform::say!("ray tracing stops: {e}");
                r.shared = None;
                r.enlarger.close();
                r.tracer = None;
                None
            }
        }
    })
}

/// Asks the card at the first call. FORGER_RAYS=off never does, and
/// FORGER_RAYS=any also takes a processor, for tests.
pub fn rays_available() -> bool {
    RAYS.with(|r| {
        let r = &mut *r.borrow_mut();
        if !std::mem::replace(&mut r.asked, true) {
            let wish = std::env::var("FORGER_RAYS").unwrap_or_default();
            if wish != "off" {
                match Tracer::open(wish == "any") {
                    Ok(mut tracer) => {
                        // FORGER_RAYS_SHARE=off takes the way over the processor.
                        r.shares = std::env::var("FORGER_RAYS_SHARE").as_deref() != Ok("off") && tracer.share(&shared::cards());
                        forger_platform::say!("ray tracing is possible on {}, pictures {}", tracer.card(), if r.shares { "stay there" } else { "go over the processor" });
                        match tracer.no_dlss() {
                            None => forger_platform::say!("DLSS is possible"),
                            Some(e) => forger_platform::say!("no DLSS: {e}"),
                        }
                        r.tracer = Some(tracer);
                        forger_platform::window::before_the_end(|| RAYS.with(|r| {
                            let r = &mut *r.borrow_mut();
                            r.shared = None;
                            r.enlarger.close();
                            r.tracer = None;
                        }));
                    }
                    Err(e) => forger_platform::say!("no ray tracing: {e}"),
                }
            }
        }
        r.tracer.is_some()
    })
}

/// Triangles that stop light, or dye it, in the format of the land.
pub fn rays_mesh(id: u32, vertices: &[f32], glass: bool) {
    with(|t| if glass { t.put_glass(id, vertices) } else { t.put(id, vertices) });
}

/// The same from a buffer that is on the card already.
pub fn rays_mesh_from_buffer(buffer: u32, id: u32, first: u32, count: u32, glass: bool) {
    let mut vertices = vec![0f32; count as usize * FLOATS];
    let each = FLOATS * 4;
    crate::bind_buffer(GL_ARRAY_BUFFER, buffer);
    const MAP_READ: u32 = 1;
    let from = gl().map_buffer_range(GL_ARRAY_BUFFER, first as isize * each as isize, (vertices.len() * 4) as isize, MAP_READ);
    if from.is_null() {
        return;
    }
    // SAFETY: OpenGL maps that many bytes, and they stay until the next line.
    unsafe { std::ptr::copy_nonoverlapping(from.cast::<u8>(), vertices.as_mut_ptr().cast::<u8>(), vertices.len() * 4) };
    // A failed unmap invalidates the bytes we just copied.
    if gl().unmap_buffer(GL_ARRAY_BUFFER) == 0 {
        return;
    }
    rays_mesh(id, &vertices, glass);
}

pub fn rays_mesh_gone(id: u32) {
    with(|t| {
        t.remove(id);
        Ok(())
    });
}

/// Mean colours of the materials.
pub fn rays_colours(colours: &[[u8; 4]]) {
    with(|t| {
        t.colours(colours);
        Ok(())
    });
}

fn half(low: u8, high: u8) -> f32 {
    let bits = u16::from_le_bytes([low, high]);
    // Good enough for light: no negative numbers, tiny ones are nothing.
    match bits >> 10 & 31 {
        0 | 31 => 0.0,
        e => (1.0 + (bits & 1023) as f32 / 1024.0) * 2f32.powi(e as i32 - 15),
    }
}

/// How bright it is on average, from some hundred points.
fn brightness(light: &[u8], sun: f32) -> f32 {
    let step = (light.len() / 8 / 499).max(1);
    let (mut sum, mut many) = (0.0, 0.0);
    for p in light.chunks_exact(8).step_by(step) {
        sum += half(p[0], p[1]) * 0.3 + half(p[2], p[3]) * 0.6 + half(p[4], p[5]) * 0.1 + half(p[6], p[7]) * sun;
        many += 1.0;
    }
    sum / f32::max(many, 1.0)
}

/// Fills the two textures. The points come from the processor, or, if `light`
/// and `lamps` are offsets, from the buffer that is bound.
fn fill(textures: [u32; 2], (width, height): (u32, u32), new: bool, light: *const u8, lamps: *const u8) {
    let gl = gl();
    let (w, h) = (width as i32, height as i32);
    for (id, internal, kind, data) in [(textures[0], RGBA16F, HALF_FLOAT, light), (textures[1], 0x8058, GL_UNSIGNED_BYTE, lamps)] {
        gl.bind_texture(GL_TEXTURE_2D, id);
        if new {
            for (key, value) in [
                (GL_TEXTURE_MIN_FILTER, GL_NEAREST),
                (GL_TEXTURE_MAG_FILTER, GL_NEAREST),
                (GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE),
                (GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE),
            ] {
                gl.tex_parameteri(GL_TEXTURE_2D, key, value as i32);
            }
            gl.tex_image_2d(GL_TEXTURE_2D, 0, internal, w, h, 0, GL_RGBA, kind, data.cast());
        } else {
            gl.tex_sub_image_2d(GL_TEXTURE_2D, 0, 0, 0, w, h, GL_RGBA, kind, data.cast());
        }
    }
}

impl Rays {
    /// The picture without a way over the processor.
    fn on_card(&mut self, view: &RayView, size: (u32, u32), new: bool, sun: f32) -> Result<f32, String> {
        let tracer = self.tracer.as_mut().ok_or("no card")?;
        if new || self.shared.is_none() {
            self.shared = None;
            let (handles, room) = tracer.handles(size.0, size.1)?;
            self.shared = Some(Shared::new(handles, room, size.0 as usize * size.1 as usize * forger_trace::POINT)?);
        }
        let shared = self.shared.as_mut().ok_or("no buffers")?;
        shared.wait(tracer.next_turn());
        let done = tracer.picture_on_card(view, size.0, size.1)?;
        let lamps = size.0 as usize * size.1 as usize * 8;
        shared.read(done.turn, || fill(self.textures, size, new, std::ptr::null(), lamps as *const u8));
        Ok(brightness(done.some, sun))
    }

    fn picture(&mut self, view: &RayView, size: (u32, u32)) -> Result<f32, String> {
        let new = std::mem::replace(&mut self.size, size) != size;
        let sun = (view.sunlight[0] * 0.3 + view.sunlight[1] * 0.6 + view.sunlight[2] * 0.1) * 0.5;
        if self.shares {
            match self.on_card(view, size, new, sun) {
                Ok(bright) => return Ok(bright),
                Err(e) => forger_platform::say!("pictures of the rays go over the processor: {e}"),
            }
            (self.shares, self.shared) = (false, None);
        }
        let tracer = self.tracer.as_mut().ok_or("no card")?;
        let all = tracer.picture(view, size.0, size.1)?;
        let (light, lamps) = all.split_at(size.0 as usize * size.1 as usize * 8);
        fill(self.textures, size, new, light.as_ptr(), lamps.as_ptr());
        Ok(brightness(light, sun))
    }
}

/// Two textures: light from around with the share of the sun in alpha, and
/// the share of the lamps in red, then the colour glass gives the sun. The
/// number says how bright it is where the player looks. `None` if it does not
/// work any more.
pub fn rays_picture(view: &RayView, width: u32, height: u32) -> Option<([u32; 2], f32)> {
    RAYS.with(|r| {
        let r = &mut *r.borrow_mut();
        r.tracer.as_ref()?;
        if r.textures[0] == 0 {
            gl().gen_textures(2, r.textures.as_mut_ptr());
        }
        let bright = match r.picture(view, (width, height)) {
            Ok(bright) => bright,
            Err(e) => {
                forger_platform::say!("ray tracing stops: {e}");
                r.shared = None;
                r.enlarger.close();
                r.tracer = None;
                return None;
            }
        };
        r.pictures += 1;
        if r.pictures % 600 == 60 {
            let t = r.tracer.as_mut()?;
            forger_platform::say!("rays: {:.1} ms per picture, {:.1} at most, {} meshes, {width}x{height}", t.cost, std::mem::take(&mut t.worst), t.meshes());
        }
        Some((r.textures, bright))
    })
}
