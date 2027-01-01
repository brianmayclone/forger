//! The shadow map that libgl keeps for its programs. The numbers follow
//! libs/libgl/src/shadow.rs of anyOS, so shadows look the same.

use std::cell::RefCell;
use std::ptr::null;

use crate::{constants::*, gl};
use forger_platform::gl as raw;

/// Points of the map as the game knows it. It makes the edges that soft.
const SIZE: u32 = 1024;
/// The real map is finer that many times. An edge can only move by whole
/// points, and the sun moves all the time, so coarse ones make it tremble.
const FINER: u32 = 4;
const UNIT: u32 = 7;

type V3 = [f32; 3];
type Mat4 = [f32; 16];

#[derive(Default)]
struct Shadow {
    framebuffer: u32,
    texture: u32,
    /// What stands still, with a map of its own as soon as it is asked for.
    still: Option<Still>,
    /// There is no room for that.
    alone: bool,
    light: Mat4,
    active: bool,
    ready: bool,
    before: [i32; 4],
    /// A place of the world that is always in the middle of a point of the map.
    anchor: Option<V3>,
    /// Points along a side, 0 before the first pass.
    size: u32,
    /// The card cannot keep up with the finest map.
    spare: bool,
}

/// The map without anything that moves.
struct Still {
    framebuffer: u32,
    texture: u32,
    /// Whether it belongs to the light of now.
    ready: bool,
}

thread_local! {
    static SHADOW: RefCell<Shadow> = RefCell::default();
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn normalize(v: V3, other: V3) -> V3 {
    let length = dot(v, v).sqrt();
    if length <= 1e-5 { other } else { v.map(|c| c / length) }
}

fn look_at(eye: V3, target: V3) -> Mat4 {
    let ahead = normalize([target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]], [0.0, -1.0, 0.0]);
    let up = if ahead[1].abs() > 0.98 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let right = normalize(cross(ahead, up), [1.0, 0.0, 0.0]);
    let up = cross(right, ahead);
    [
        right[0], up[0], -ahead[0], 0.0, right[1], up[1], -ahead[1], 0.0, right[2], up[2], -ahead[2], 0.0,
        -dot(right, eye), -dot(up, eye), dot(ahead, eye), 1.0,
    ]
}

fn multiply(a: &Mat4, b: &Mat4) -> Mat4 {
    std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[i / 4 * 4 + k]).sum())
}

/// How far the player gets from the anchor before it follows.
const ROPE: f32 = 24.0;

/// The view of the sun on a cube around `target`.
fn light(eye: V3, target: V3, radius: f32, anchor: V3, size: u32) -> Mat4 {
    let radius = radius.max(1.0);
    let view = look_at(eye, target);
    let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for corner in 0..8 {
        let p: V3 = std::array::from_fn(|k| target[k] + if corner >> k & 1 == 1 { radius } else { -radius });
        for k in 0..3 {
            let v = view[k] * p[0] + view[4 + k] * p[1] + view[8 + k] * p[2] + view[12 + k];
            let v = if k == 2 { -v } else { v };
            (low[k], high[k]) = (low[k].min(v), high[k].max(v));
        }
    }
    let (side, deep) = ((radius * 0.15).max(0.5), (radius * 0.35).max(1.0));
    let (l, r, b, t) = (low[0] - side, high[0] + side, low[1] - side, high[1] + side);
    let near = (low[2] - deep).max(0.1);
    let far = (high[2] + deep).max(near + 1.0);
    let mut project = [0.0; 16];
    (project[0], project[5], project[10], project[15]) = (2.0 / (r - l), 2.0 / (t - b), -2.0 / (far - near), 1.0);
    (project[12], project[13], project[14]) = (-(r + l) / (r - l), -(t + b) / (t - b), -(far + near) / (far - near));
    let mut light = multiply(&project, &view);
    // Whole points of the map, so shadows stand still while the player walks.
    // Counted from a place nearby: the sun turns all the time, and seen from
    // far away the smallest turn would move the points at random.
    let half = size as f32 / 2.0;
    for k in 0..2 {
        let at = (light[k] * anchor[0] + light[4 + k] * anchor[1] + light[8 + k] * anchor[2] + light[12 + k]) * half;
        light[12 + k] += (at.round() - at) / half;
    }
    light
}

/// Whether a processor plays graphics card.
pub(crate) fn by_processor() -> bool {
    let card = gl().text(GL_RENDERER).to_lowercase();
    ["llvmpipe", "softpipe", "swiftshader", "software"].iter().any(|n| card.contains(n))
}

/// A processor that plays graphics card has no time for fine maps.
fn best_size() -> u32 {
    let slow = by_processor();
    let wish = std::env::var("FORGER_SHADOWS").ok().and_then(|v| v.parse().ok());
    let most = gl().number(GL_MAX_TEXTURE_SIZE).max(SIZE as i32) as u32;
    wish.unwrap_or(if slow { SIZE } else { SIZE * FINER }).clamp(SIZE, most)
}

impl Shadow {
    fn create(&mut self) {
        let gl = gl();
        self.size = best_size();
        if self.spare {
            self.size = (self.size / 2).max(SIZE);
        }
        (self.framebuffer, self.texture) = map(self.size);
    }

    fn release(&mut self) {
        let still = self.still.take().map(|s| (s.framebuffer, s.texture));
        for (framebuffer, texture) in [Some((self.framebuffer, self.texture)), still].into_iter().flatten() {
            gl().delete_framebuffers(1, &framebuffer);
            gl().delete_textures(1, &texture);
        }
        (self.framebuffer, self.texture, self.ready, self.alone) = (0, 0, false, false);
    }

    /// A second map with what is in the first one. `None` if the card has no
    /// memory for it or cannot copy there and back, then the land is drawn
    /// each time. Later copies are the same ones, asking again would only make
    /// the card wait.
    fn second(&self) -> Option<Still> {
        let gl = gl();
        while gl.get_error() != 0 {}
        let (framebuffer, texture) = map(self.size);
        let mut works = gl.check_framebuffer_status(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE && gl.get_error() == 0;
        // Nothing comes back from a copy that failed, the first map is good.
        for (from, into) in [(self.framebuffer, framebuffer), (framebuffer, self.framebuffer)] {
            if works {
                self.copy(from, into);
                works = gl.get_error() == 0;
            }
        }
        if works {
            return Some(Still { framebuffer, texture, ready: false });
        }
        crate::bind_framebuffer(GL_FRAMEBUFFER, self.framebuffer);
        gl.delete_framebuffers(1, &framebuffer);
        gl.delete_textures(1, &texture);
        while gl.get_error() != 0 {}
        None
    }

    /// Copy the depth of one framebuffer into the other.
    fn copy(&self, from: u32, into: u32) {
        let (gl, size) = (gl(), self.size as i32);
        gl.bind_framebuffer(raw::READ_FRAMEBUFFER, from);
        gl.bind_framebuffer(raw::DRAW_FRAMEBUFFER, into);
        gl.blit_framebuffer(0, 0, size, size, 0, 0, size, size, GL_DEPTH_BUFFER_BIT, GL_NEAREST);
        crate::bind_framebuffer(GL_FRAMEBUFFER, self.framebuffer);
    }
}

/// A framebuffer that has only depth, and its texture.
fn map(size: u32) -> (u32, u32) {
    let (gl, size) = (gl(), size as i32);
    let (mut framebuffer, mut texture) = (0, 0);
    gl.gen_textures(1, &mut texture);
    gl.bind_texture(GL_TEXTURE_2D, texture);
    for (key, value) in [
        (GL_TEXTURE_MIN_FILTER, GL_NEAREST),
        (GL_TEXTURE_MAG_FILTER, GL_NEAREST),
        (GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE),
        (GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(GL_TEXTURE_2D, key, value as i32);
    }
    gl.tex_image_2d(GL_TEXTURE_2D, 0, 0x81A6, size, size, 0, GL_DEPTH_COMPONENT, GL_UNSIGNED_INT, null());
    gl.gen_framebuffers(1, &mut framebuffer);
    gl.bind_framebuffer(GL_FRAMEBUFFER, framebuffer);
    gl.framebuffer_texture_2d(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_TEXTURE_2D, texture, 0);
    // Only depth, no colours.
    gl.draw_buffers(1, &0);
    gl.read_buffer(0);
    (framebuffer, texture)
}

/// Draw what throws shadows after this. Light comes from the first point.
pub fn shadow_pass_begin(lx: f32, ly: f32, lz: f32, tx: f32, ty: f32, tz: f32, radius: f32) -> bool {
    SHADOW.with(|s| {
        let s = &mut *s.borrow_mut();
        if s.framebuffer == 0 {
            s.create();
        }
        let target = [tx, ty, tz];
        let anchor = s.anchor.filter(|a| (0..3).all(|k| (a[k] - target[k]).abs() < ROPE)).unwrap_or(target);
        s.anchor = Some(anchor);
        s.light = light([lx, ly, lz], target, radius, anchor, s.size);
        s.before = crate::VIEWPORT.get();
        crate::bind_framebuffer(GL_FRAMEBUFFER, s.framebuffer);
        crate::viewport(0, 0, s.size as i32, s.size as i32);
        gl().clear(GL_DEPTH_BUFFER_BIT);
        (s.active, s.ready) = (true, false);
        if let Some(still) = &mut s.still {
            still.ready = false;
        }
        true
    })
}

/// Whether the map should be half as fine, for a card that cannot keep up.
/// There is none until the next pass if that changes.
pub fn shadow_spare(spare: bool) {
    SHADOW.with(|s| {
        let s = &mut *s.borrow_mut();
        if s.spare != spare && !s.active {
            s.spare = spare;
            if s.framebuffer != 0 {
                s.release();
            }
        }
    });
}

/// All that stands still is drawn: keep it for `shadow_pass_again`.
pub fn shadow_pass_keep() {
    SHADOW.with(|s| {
        let s = &mut *s.borrow_mut();
        if !s.active {
            return;
        }
        if let Some(still) = &s.still {
            s.copy(s.framebuffer, still.framebuffer);
        } else if !s.alone {
            s.still = s.second();
            s.alone = s.still.is_none();
        }
        if let Some(still) = &mut s.still {
            still.ready = true;
        }
    });
}

/// Begin another pass with the light of the last one and what was kept then.
/// False if there is nothing.
pub fn shadow_pass_again() -> bool {
    SHADOW.with(|s| {
        let s = &mut *s.borrow_mut();
        let Some(still) = s.still.as_ref().filter(|still| still.ready && s.ready) else { return false };
        s.before = crate::VIEWPORT.get();
        s.copy(still.framebuffer, s.framebuffer);
        crate::viewport(0, 0, s.size as i32, s.size as i32);
        (s.active, s.ready) = (true, false);
        true
    })
}

pub fn shadow_pass_end() {
    SHADOW.with(|s| {
        let s = &mut *s.borrow_mut();
        if std::mem::take(&mut s.active) {
            crate::bind_framebuffer(GL_FRAMEBUFFER, 0);
            let [x, y, w, h] = s.before;
            crate::viewport(x, y, w, h);
            s.ready = true;
        }
    });
}

/// Valid until the next pass begins, null without one.
pub fn shadow_get_light_mvp() -> *const f32 {
    SHADOW.with(|s| {
        let s = s.borrow();
        if s.ready || s.active { s.light.as_ptr() } else { null() }
    })
}
pub fn shadow_available() -> bool {
    SHADOW.with(|s| s.borrow().ready)
}
pub fn shadow_get_unit() -> u32 {
    UNIT
}
pub fn shadow_get_texture() -> u32 {
    SHADOW.with(|s| s.borrow().texture)
}
/// Not the real size, see `FINER`.
pub fn shadow_get_map_size() -> u32 {
    SIZE
}

/// The game may wish for a finer map. The size is fixed here, so the answer is
/// always the one in use.
pub fn shadow_set_map_size(_size: u32) -> u32 {
    shadow_get_map_size()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a place is on the map, in points.
    fn on_map(light: &Mat4, p: V3) -> [f32; 2] {
        [0, 1].map(|k| (light[k] * p[0] + light[4 + k] * p[1] + light[8 + k] * p[2] + light[12 + k]) * SIZE as f32 / 2.0)
    }

    #[test]
    fn a_turning_sun_does_not_shake_the_map() {
        let anchor = [-2968.3, 72.0, -106.7];
        let sun = |angle: f32, target: V3| {
            let to = [angle.cos() * 0.8, angle.sin(), 0.5];
            light(std::array::from_fn(|k| target[k] + to[k] * 60.0), target, 42.0, anchor, SIZE)
        };
        let place = anchor.map(|v| v + 5.0);
        let mut last = on_map(&sun(0.8, anchor), place);
        for i in 1..200 {
            let now = on_map(&sun(0.8 + i as f32 * 0.0002, anchor), place);
            assert!((0..2).all(|k| (now[k] - last[k]).abs() < 0.12), "{i}: {last:?} {now:?}");
            last = now;
        }
        // Somebody who walks moves the map by whole points.
        for i in 0..50 {
            let there = on_map(&sun(0.8, [anchor[0] + i as f32 * 0.13, anchor[1], anchor[2]]), place);
            let first = on_map(&sun(0.8, anchor), place);
            assert!((0..2).all(|k| { let by = there[k] - first[k]; (by - by.round()).abs() < 0.03 }), "{i}: {first:?} {there:?}");
        }
    }
}
