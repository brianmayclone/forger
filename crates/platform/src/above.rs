//! Shows the finished picture, which stays on the graphics card, with the
//! canvas above it. As web/screen.js, and leaves OpenGL as it was.

use std::ptr::null;

use crate::bands::{changes, rows, Sums, BANDS};
use crate::gl::{self, Gl};

const VERTICES: &str = "out vec2 at;
void main() {
  vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0;
  at = vec2(p.x, 1.0 - p.y);
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}";
// What lies above is weakened by its alpha already. Both have their first row
// at the top.
const POINTS: &str = "uniform sampler2D scene, above;
in vec2 at;
out vec4 color;
void main() {
  vec4 over = texture(above, at)ORDER;
  color = vec4(over.rgb + texture(scene, at).rgb * (1.0 - over.a), 1.0);
}";

// OpenGL ES takes the colours only as they lie in memory: blue, green, red.
const HEAD: &str = if gl::ES { "#version 300 es\nprecision highp float;\n" } else { "#version 330 core\n" };
const ORDER: &str = if gl::ES { ".bgra" } else { "" };
const KIND: (u32, u32) = if gl::ES { (gl::RGBA, gl::UNSIGNED_BYTE) } else { (gl::BGRA, gl::PACKED) };

const TEXTURE0: u32 = 0x84C0;
const ON: [u32; 4] = [0x0B71, 0x0BE2, 0x0B44, 0x0C11];

pub struct Above {
    program: u32,
    array: u32,
    texture: u32,
    size: (u32, u32),
    before: Sums,
}

impl Above {
    /// `None` if the driver does not take the program.
    pub fn new(gl: &Gl) -> Option<Self> {
        let program = gl.create_program();
        for (kind, text) in [(0x8B31, VERTICES), (0x8B30, POINTS)] {
            let shader = gl.create_shader(kind);
            let text = format!("{HEAD}{}", text.replace("ORDER", ORDER));
            gl.shader_source(shader, 1, &text.as_ptr().cast(), &(text.len() as i32));
            gl.compile_shader(shader);
            gl.attach_shader(program, shader);
        }
        gl.link_program(program);
        let mut linked = 0;
        gl.get_programiv(program, 0x8B82, &mut linked);
        if linked == 0 {
            return None;
        }
        let before = gl.number(0x8B8D) as u32;
        gl.use_program(program);
        gl.uniform1i(gl.get_uniform_location(program, c"scene".as_ptr()), 0);
        gl.uniform1i(gl.get_uniform_location(program, c"above".as_ptr()), 1);
        gl.use_program(before);
        let (mut array, mut texture) = (0, 0);
        gl.gen_vertex_arrays(1, &mut array);
        gl.gen_textures(1, &mut texture);
        Some(Self { program, array, texture, size: (0, 0), before: [0; BANDS as usize] })
    }

    /// Fill the window of this size.
    pub fn draw(&mut self, gl: &Gl, scene: u32, pixels: &[u32], size: (u32, u32), window: (i32, i32)) {
        let old = [0x8B8D, 0x85B5, 0x84E0, gl::DRAW_FRAMEBUFFER_BINDING].map(|k| gl.number(k) as u32);
        let on = ON.map(|k| gl.number(k) != 0);
        let (mut view, mut mask) = ([0; 4], [0; 4]);
        gl.get_integerv(0x0BA2, view.as_mut_ptr());
        gl.get_integerv(0x0C23, mask.as_mut_ptr());
        let bound = [scene, self.texture].map(|texture| {
            gl.active_texture(TEXTURE0 + (texture == self.texture) as u32);
            let old = gl.number(gl::TEXTURE_BINDING_2D) as u32;
            gl.bind_texture(gl::TEXTURE_2D, texture);
            for (key, value) in [(0x2801, gl::LINEAR), (0x2800, gl::LINEAR), (0x2802, 0x812F), (0x2803, 0x812F)] {
                gl.tex_parameteri(gl::TEXTURE_2D, key, value as i32);
            }
            old
        });
        let (w, h) = (size.0 as i32, size.1 as i32);
        let mut changed = changes(&mut self.before, pixels, size.0, size.1);
        if self.size != size {
            self.size = size;
            gl.tex_image_2d(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, w, h, 0, KIND.0, KIND.1, null());
            changed = u32::MAX;
        }
        for (first, n) in rows(changed, size.1) {
            let part = &pixels[(first * size.0) as usize..];
            gl.tex_sub_image_2d(gl::TEXTURE_2D, 0, 0, first as i32, w, n as i32, KIND.0, KIND.1, part.as_ptr().cast());
        }
        ON.iter().for_each(|k| gl.disable(*k));
        gl.color_mask(1, 1, 1, 1);
        gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, 0);
        gl.viewport(0, 0, window.0, window.1);
        gl.use_program(self.program);
        gl.bind_vertex_array(self.array);
        gl.draw_arrays(0x0004, 0, 3);
        for (i, texture) in bound.into_iter().enumerate().rev() {
            gl.active_texture(TEXTURE0 + i as u32);
            gl.bind_texture(gl::TEXTURE_2D, texture);
        }
        gl.use_program(old[0]);
        gl.bind_vertex_array(old[1]);
        gl.active_texture(old[2]);
        gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, old[3]);
        gl.viewport(view[0], view[1], view[2], view[3]);
        let [r, g, b, a] = mask.map(|m: i32| (m != 0) as u8);
        gl.color_mask(r, g, b, a);
        ON.iter().zip(on).filter(|(_, on)| *on).for_each(|(k, _)| gl.enable(*k));
    }

    pub fn release(&self, gl: &Gl) {
        gl.delete_textures(1, &self.texture);
    }
}
