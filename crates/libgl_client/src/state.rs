use std::cell::Cell;

use crate::{constants::*, gl};

pub fn get_error() -> GLenum {
    if REFUSED.replace(false) {
        return 0x0505; // GL_OUT_OF_MEMORY
    }
    gl().get_error()
}
pub fn enable(cap: GLenum) {
    gl().enable(cap);
}
pub fn disable(cap: GLenum) {
    gl().disable(cap);
}
pub fn blend_func(src: GLenum, dst: GLenum) {
    gl().blend_func(src, dst);
}
pub fn blend_func_separate(src: GLenum, dst: GLenum, src_alpha: GLenum, dst_alpha: GLenum) {
    gl().blend_func_separate(src, dst, src_alpha, dst_alpha);
}
pub fn depth_func(func: GLenum) {
    gl().depth_func(func);
}
pub fn depth_mask(on: bool) {
    gl().depth_mask(on as u8);
}
pub fn cull_face(mode: GLenum) {
    gl().cull_face(mode);
}
/// Turned over like the picture itself.
pub fn front_face(mode: GLenum) {
    gl().front_face(if mode == GL_CW { GL_CCW } else { GL_CW });
}
pub fn viewport(x: i32, y: i32, w: i32, h: i32) {
    VIEWPORT.set([x, y, w, h]);
    gl().viewport(x, y, w, h);
}
pub fn clear_color(r: f32, g: f32, b: f32, a: f32) {
    gl().clear_color(r, g, b, a);
}
pub fn clear(mask: GLbitfield) {
    gl().clear(mask);
}
pub fn color_mask(r: bool, g: bool, b: bool, a: bool) {
    gl().color_mask(r as u8, g as u8, b as u8, a as u8);
}
pub fn flush() {
    gl().flush();
}
pub fn finish() {
    gl().finish();
}

thread_local! {
    /// A picture of materials was too large for a phone.
    pub(crate) static REFUSED: Cell<bool> = const { Cell::new(false) };
    pub(crate) static VIEWPORT: Cell<[i32; 4]> = const { Cell::new([0; 4]) };
    static CAPTURED: Cell<bool> = const { Cell::new(false) };
    static PLAIN: Cell<bool> = const { Cell::new(false) };
}

/// The window holds the mouse, this only remembers it as libgl does.
pub fn set_cursor_captured(on: bool) -> bool {
    CAPTURED.replace(on)
}

/// There is no other way to draw than OpenGL. Browsers on some phones do not
/// survive the large shaders, there the game can do with its plain ones.
pub fn set_hw_backend(on: bool) {
    if cfg!(target_family = "wasm") {
        PLAIN.set(!on);
    } else if !on {
        forger_platform::say!("--software only works in anyOS");
    }
}
pub fn get_hw_backend() -> bool {
    !PLAIN.get()
}

/// The window waits for the screen.
pub fn set_target_refresh_hz(_hz: u32) {}

/// The sky of the software renderer of anyOS, a shader draws it here.
pub fn forger_sky_fill(_params: &[f32]) {}
