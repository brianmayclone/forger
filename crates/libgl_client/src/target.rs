//! What the game takes for the window: a texture with depth. It can be drawn
//! into like the window and read back in the order of anyOS.

use std::cell::{Cell, RefCell};
use std::ptr::null;

use forger_platform::gl as raw;

use crate::{constants::*, gl};

const DEPTH_COMPONENT24: i32 = 0x81A6;

#[derive(Default)]
struct Screen {
    framebuffer: u32,
    color: u32,
    depth: u32,
    width: u32,
    height: u32,
    pixels: Vec<u32>,
}

thread_local! {
    static SCREEN: RefCell<Screen> = RefCell::default();
    static BOUND: Cell<u32> = const { Cell::new(0) };
}

/// Prepares OpenGL for the game.
pub fn gl_init(width: u32, height: u32) {
    let gl = gl();
    let mut array = 0;
    gl.gen_vertex_arrays(1, &mut array);
    gl.bind_vertex_array(array);
    crate::front_face(GL_CCW);
    // The size of points and lines of pictures have no gaps.
    gl.pixel_storei(0x0CF5, 1);
    gl.pixel_storei(0x0D05, 1);
    SCREEN.with(|s| {
        let s = &mut *s.borrow_mut();
        gl.gen_framebuffers(1, &mut s.framebuffer);
        gl.gen_textures(1, &mut s.color);
        gl.gen_textures(1, &mut s.depth);
    });
    gl_resize(width, height);
    bind_framebuffer(GL_FRAMEBUFFER, 0);
    crate::viewport(0, 0, width as i32, height as i32);
}

pub fn gl_resize(width: u32, height: u32) {
    SCREEN.with(|s| {
        let s = &mut *s.borrow_mut();
        if width == 0 || height == 0 || (width, height) == (s.width, s.height) {
            return;
        }
        (s.width, s.height) = (width, height);
        let (gl, w, h) = (gl(), width as i32, height as i32);
        let (texture, framebuffer) = (gl.number(raw::TEXTURE_BINDING_2D) as u32, gl.number(raw::DRAW_FRAMEBUFFER_BINDING) as u32);
        gl.bind_framebuffer(GL_FRAMEBUFFER, s.framebuffer);
        gl.bind_texture(GL_TEXTURE_2D, s.color);
        gl.tex_image_2d(GL_TEXTURE_2D, 0, raw::RGBA8 as i32, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, null());
        gl.framebuffer_texture_2d(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, s.color, 0);
        gl.bind_texture(GL_TEXTURE_2D, s.depth);
        gl.tex_image_2d(GL_TEXTURE_2D, 0, DEPTH_COMPONENT24, w, h, 0, GL_DEPTH_COMPONENT, GL_UNSIGNED_INT, null());
        gl.framebuffer_texture_2d(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_TEXTURE_2D, s.depth, 0);
        gl.bind_texture(GL_TEXTURE_2D, texture);
        gl.bind_framebuffer(GL_FRAMEBUFFER, framebuffer);
    });
}

/// Whether the finished picture stays on the graphics card. The window then
/// shows it below the canvas, which has to be clear where nothing lies over it.
/// Ask for every picture: later this may depend on the graphics card.
#[inline]
pub fn picture_stays() -> bool {
    cfg!(target_family = "wasm")
}

/// Whether the picture is drawn in main memory, where the game may write to it.
#[inline]
pub fn draws_in_memory() -> bool {
    false
}

/// The picture is finished. In browsers it stays where it is, the page shows
/// it below the canvas. What comes back is only good to be not null.
#[cfg(target_family = "wasm")]
pub fn swap_buffers() -> *const u32 {
    SCREEN.with(|s| {
        let s = s.borrow();
        forger_platform::window::scene(s.color, s.width, s.height);
        s.pixels.as_ptr()
    })
}

/// The finished picture as ARGB, valid until the next call.
#[cfg(not(target_family = "wasm"))]
pub fn swap_buffers() -> *const u32 {
    SCREEN.with(|s| {
        let s = &mut *s.borrow_mut();
        let gl = gl();
        s.pixels.resize((s.width * s.height) as usize, 0);
        gl.bind_framebuffer(raw::READ_FRAMEBUFFER, s.framebuffer);
        // OpenGL ES gives only bytes in the order R, G, B, A.
        let (format, kind) = if raw::ES { (GL_RGBA, GL_UNSIGNED_BYTE) } else { (raw::BGRA, raw::PACKED) };
        gl.read_pixels(0, 0, s.width as i32, s.height as i32, format, kind, s.pixels.as_mut_ptr().cast());
        s.pixels.iter_mut().for_each(|p| *p = if raw::ES { argb(*p) } else { *p } | 0xFF00_0000);
        gl.bind_framebuffer(raw::READ_FRAMEBUFFER, real(BOUND.get(), s.framebuffer));
        s.pixels.as_ptr()
    })
}

/// Four bytes R, G, B, A in memory as one number.
#[cfg(not(target_family = "wasm"))]
fn argb(bytes: u32) -> u32 {
    u32::from_be(bytes).rotate_right(8)
}

fn real(id: u32, screen: u32) -> u32 {
    if id == 0 { screen } else { id }
}

pub fn gen_framebuffers(n: i32, ids: &mut [u32]) {
    gl().gen_framebuffers(n.min(ids.len() as i32), ids.as_mut_ptr());
}
pub fn delete_framebuffers(n: i32, ids: &[u32]) {
    gl().delete_framebuffers(n.min(ids.len() as i32), ids.as_ptr());
}
pub fn bind_framebuffer(target: GLenum, id: u32) {
    BOUND.set(id);
    gl().bind_framebuffer(target, real(id, SCREEN.with(|s| s.borrow().framebuffer)));
}
pub fn framebuffer_texture_2d(target: GLenum, place: GLenum, kind: GLenum, texture: u32, level: i32) {
    gl().framebuffer_texture_2d(target, place, kind, texture, level);
}
pub fn check_framebuffer_status(target: GLenum) -> GLenum {
    gl().check_framebuffer_status(target)
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    #[test]
    fn bytes_become_argb() {
        assert_eq!(super::argb(u32::from_ne_bytes([0x11, 0x22, 0x33, 0x44])), 0x4411_2233);
    }
}
