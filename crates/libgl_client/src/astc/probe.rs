//! Whether a driver that promises ASTC also shows it. Emulators of Android do
//! not in layers: they stay black without any error.

use crate::{constants::*, gl};
use std::ptr::null;

const ARRAY: u32 = GL_TEXTURE_2D_ARRAY;
const COLOUR: [u8; 4] = [200, 100, 50, 255];

const VERTEX: &str = "#version 300 es
void main() {
    gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0);
}
";
const FRAGMENT: &str = "#version 300 es
precision highp float;
uniform highp sampler2DArray uLayers;
out vec4 color;
void main() {
    color = texelFetch(uLayers, ivec3(1, 1, 1), 0);
}
";

/// Draws one point of the second layer and looks at it. Leaves the bindings
/// as they were.
pub fn shows() -> bool {
    let gl = gl();
    let [bound, program, framebuffer] = [0x8C1D, 0x8B8D, forger_platform::gl::DRAW_FRAMEBUFFER_BINDING].map(|key| gl.number(key) as u32);
    let mut view = [0; 4];
    gl.get_integerv(0x0BA2, view.as_mut_ptr());
    let block = super::write([COLOUR; 2], [0; 16], true, true);
    let (mut id, mut target, mut place) = (0, 0, 0);
    gl.gen_textures(1, &mut id);
    gl.bind_texture(ARRAY, id);
    for key in [GL_TEXTURE_MIN_FILTER, GL_TEXTURE_MAG_FILTER] {
        gl.tex_parameteri(ARRAY, key, GL_NEAREST as i32);
    }
    gl.compressed_tex_image_3d(ARRAY, 0, super::KIND, 4, 4, 2, 0, 32, null());
    gl.compressed_tex_sub_image_3d(ARRAY, 0, 0, 0, 1, 4, 4, 1, super::KIND, 16, block.as_ptr().cast());

    let drawn = crate::create_program();
    for (kind, source) in [(GL_VERTEX_SHADER, VERTEX), (GL_FRAGMENT_SHADER, FRAGMENT)] {
        let shader = gl.create_shader(kind);
        gl.shader_source(shader, 1, &source.as_ptr().cast(), &(source.len() as i32));
        gl.compile_shader(shader);
        gl.attach_shader(drawn, shader);
        gl.delete_shader(shader);
    }
    crate::link_program(drawn);
    gl.gen_textures(1, &mut target);
    gl.bind_texture(GL_TEXTURE_2D, target);
    gl.tex_image_2d(GL_TEXTURE_2D, 0, forger_platform::gl::RGBA8 as i32, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, null());
    gl.gen_framebuffers(1, &mut place);
    gl.bind_framebuffer(GL_FRAMEBUFFER, place);
    gl.framebuffer_texture_2d(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, target, 0);
    gl.viewport(0, 0, 1, 1);
    gl.use_program(drawn);
    // The layers are in the unit that is active now.
    gl.uniform1i(gl.get_uniform_location(drawn, c"uLayers".as_ptr()), gl.number(0x84E0) - GL_TEXTURE0 as i32);
    gl.draw_arrays(GL_TRIANGLES, 0, 3);
    let mut seen = [0u8; 4];
    gl.read_pixels(0, 0, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, seen.as_mut_ptr().cast());

    gl.use_program(program);
    gl.bind_framebuffer(GL_FRAMEBUFFER, framebuffer);
    gl.viewport(view[0], view[1], view[2], view[3]);
    gl.bind_texture(GL_TEXTURE_2D, 0);
    gl.bind_texture(ARRAY, bound);
    gl.delete_framebuffers(1, &place);
    gl.delete_textures(2, [id, target].as_ptr());
    gl.delete_program(drawn);
    // An error here only means no.
    while gl.get_error() != 0 {}
    let right = seen.iter().zip(COLOUR).all(|(a, b)| a.abs_diff(b) < 6);
    forger_platform::say!("materials as ASTC: {}", if right { "yes" } else { "promised, but not shown" });
    right
}
