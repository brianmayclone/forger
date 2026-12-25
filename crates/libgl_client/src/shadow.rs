//! The shadow map that libgl keeps for its programs. The numbers follow
//! libs/libgl/src/shadow.rs of anyOS, so shadows look the same.

use std::cell::RefCell;
use std::ptr::null;

use crate::{constants::*, gl};

const SIZE: u32 = 1024;
const UNIT: u32 = 7;

type V3 = [f32; 3];
type Mat4 = [f32; 16];

#[derive(Default)]
struct Shadow {
    framebuffer: u32,
    texture: u32,
    light: Mat4,
    active: bool,
    ready: bool,
    before: [i32; 4],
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

/// The view of the sun on a cube around `target`.
fn light(eye: V3, target: V3, radius: f32) -> Mat4 {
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
    let half = SIZE as f32 / 2.0;
    for at in [12, 13] {
        light[at] = (light[at] * half).round() / half;
    }
    light
}

impl Shadow {
    fn create(&mut self) {
        let gl = gl();
        gl.gen_textures(1, &mut self.texture);
        gl.bind_texture(GL_TEXTURE_2D, self.texture);
        for (key, value) in [
            (GL_TEXTURE_MIN_FILTER, GL_NEAREST),
            (GL_TEXTURE_MAG_FILTER, GL_NEAREST),
            (GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE),
            (GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(GL_TEXTURE_2D, key, value as i32);
        }
        gl.tex_image_2d(GL_TEXTURE_2D, 0, 0x81A6, SIZE as i32, SIZE as i32, 0, GL_DEPTH_COMPONENT, GL_UNSIGNED_INT, null());
        gl.gen_framebuffers(1, &mut self.framebuffer);
        gl.bind_framebuffer(GL_FRAMEBUFFER, self.framebuffer);
        gl.framebuffer_texture_2d(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_TEXTURE_2D, self.texture, 0);
        // Only depth, no colours.
        gl.draw_buffer(0);
        gl.read_buffer(0);
    }
}

/// Draw what throws shadows after this. Light comes from the first point.
pub fn shadow_pass_begin(lx: f32, ly: f32, lz: f32, tx: f32, ty: f32, tz: f32, radius: f32) -> bool {
    SHADOW.with(|s| {
        let s = &mut *s.borrow_mut();
        if s.framebuffer == 0 {
            s.create();
        }
        s.light = light([lx, ly, lz], [tx, ty, tz], radius);
        s.before = crate::VIEWPORT.get();
        crate::bind_framebuffer(GL_FRAMEBUFFER, s.framebuffer);
        crate::viewport(0, 0, SIZE as i32, SIZE as i32);
        gl().clear(GL_DEPTH_BUFFER_BIT);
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
pub fn shadow_get_map_size() -> u32 {
    SIZE
}
