//! Light that follows rays, for cards that can. The game hands over what it
//! draws and gets two textures of the size of the picture, see `forger_trace`.
//! Not a part of libgl of anyOS, the game asks for it only with `native`.

use std::cell::RefCell;

pub use forger_trace::View as RayView;
use forger_trace::{Tracer, FLOATS};

use crate::{constants::*, gl};

const RGBA16F: i32 = 0x881A;
const HALF_FLOAT: u32 = 0x140B;

#[derive(Default)]
struct Rays {
    asked: bool,
    tracer: Option<Tracer>,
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
                    Ok(tracer) => {
                        forger_platform::say!("ray tracing is possible on {}", tracer.card());
                        r.tracer = Some(tracer);
                        forger_platform::window::before_the_end(|| RAYS.with(|r| r.borrow_mut().tracer = None));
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
    gl().get_buffer_sub_data(GL_ARRAY_BUFFER, first as isize * each as isize, (vertices.len() * 4) as isize, vertices.as_mut_ptr().cast());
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

/// Two textures: light from around with the share of the sun in alpha, and
/// the share of the lamps in red, then the colour glass gives the sun. The number says how bright it is where the
/// player looks. `None` if it does not work any more.
pub fn rays_picture(view: &RayView, width: u32, height: u32) -> Option<([u32; 2], f32)> {
    let (textures, new) = RAYS.with(|r| {
        let r = &mut *r.borrow_mut();
        if r.textures[0] == 0 {
            gl().gen_textures(2, r.textures.as_mut_ptr());
        }
        (r.textures, std::mem::replace(&mut r.size, (width, height)) != (width, height))
    });
    let cost = with(|t| {
        let all = t.picture(view, width, height)?;
        let (light, lamps) = all.split_at(width as usize * height as usize * 8);
        let gl = gl();
        for (id, internal, kind, data) in [(textures[0], RGBA16F, HALF_FLOAT, light), (textures[1], 0x8058, GL_UNSIGNED_BYTE, lamps)] {
            gl.bind_texture(GL_TEXTURE_2D, id);
            let (w, h) = (width as i32, height as i32);
            if new {
                for (key, value) in [
                    (GL_TEXTURE_MIN_FILTER, GL_NEAREST),
                    (GL_TEXTURE_MAG_FILTER, GL_NEAREST),
                    (GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE),
                    (GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE),
                ] {
                    gl.tex_parameteri(GL_TEXTURE_2D, key, value as i32);
                }
                gl.tex_image_2d(GL_TEXTURE_2D, 0, internal, w, h, 0, GL_RGBA, kind, data.as_ptr().cast());
            } else {
                gl.tex_sub_image_2d(GL_TEXTURE_2D, 0, 0, 0, w, h, GL_RGBA, kind, data.as_ptr().cast());
            }
        }
        let bright = brightness(light, (view.sunlight[0] * 0.3 + view.sunlight[1] * 0.6 + view.sunlight[2] * 0.1) * 0.5);
        Ok((t.cost, t.meshes(), bright))
    })?;
    RAYS.with(|r| {
        let r = &mut *r.borrow_mut();
        r.pictures += 1;
        if r.pictures % 600 == 60 {
            forger_platform::say!("rays: {:.1} ms per picture, {} meshes, {width}x{height}", cost.0, cost.1);
        }
    });
    Some((textures, cost.2))
}
