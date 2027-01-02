//! Whether a driver really shows layers of pictures, and ASTC in them. Some
//! emulators of Android promise both, stay black and report no error.

use crate::{constants::*, gl};
use std::ptr::null;

const ARRAY: u32 = GL_TEXTURE_2D_ARRAY;
const COLOUR: [u8; 4] = [200, 100, 50, 255];
/// As the materials of the game: many layers, and smaller sizes of each.
const SIDE: i32 = 16;
const LEVELS: i32 = 5;
const LAYERS: i32 = 150;

const VERTEX: &str = "#version 300 es
void main() {
    gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0);
}
";
const FRAGMENT: &str = "#version 300 es
precision highp float;
uniform highp sampler2DArray uLayers;
uniform vec2 uAt;
out vec4 color;
void main() {
    color = textureLod(uLayers, vec3(0.5, 0.5, uAt.x), uAt.y);
}
";

/// The colour in the middle of a layer of the array that is bound. Leaves the
/// bindings as they were.
pub fn colour(layer: i32, level: i32) -> [u8; 4] {
    let gl = gl();
    let [flat, program, framebuffer] = [forger_platform::gl::TEXTURE_BINDING_2D, 0x8B8D, forger_platform::gl::DRAW_FRAMEBUFFER_BINDING].map(|key| gl.number(key) as u32);
    let mut view = [0; 4];
    gl.get_integerv(0x0BA2, view.as_mut_ptr());
    let drawn = crate::create_program();
    for (kind, source) in [(GL_VERTEX_SHADER, VERTEX), (GL_FRAGMENT_SHADER, FRAGMENT)] {
        let shader = gl.create_shader(kind);
        gl.shader_source(shader, 1, &source.as_ptr().cast(), &(source.len() as i32));
        gl.compile_shader(shader);
        gl.attach_shader(drawn, shader);
        gl.delete_shader(shader);
    }
    crate::link_program(drawn);
    let (mut target, mut place) = (0, 0);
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
    gl.uniform2f(gl.get_uniform_location(drawn, c"uAt".as_ptr()), layer as f32, level as f32);
    // The game hides the backs of its surfaces, and this may be one.
    let on = [0x0B44, 0x0C11, 0x0B71, 0x0BE2].map(|key| (key, gl.number(key) != 0));
    on.iter().for_each(|(key, _)| gl.disable(*key));
    gl.draw_arrays(GL_TRIANGLES, 0, 3);
    on.iter().filter(|(_, on)| *on).for_each(|(key, _)| gl.enable(*key));
    let mut seen = [0u8; 4];
    gl.read_pixels(0, 0, 1, 1, GL_RGBA, GL_UNSIGNED_BYTE, seen.as_mut_ptr().cast());
    gl.use_program(program);
    gl.bind_framebuffer(GL_FRAMEBUFFER, framebuffer);
    gl.viewport(view[0], view[1], view[2], view[3]);
    gl.bind_texture(GL_TEXTURE_2D, flat);
    gl.delete_framebuffers(1, &place);
    gl.delete_textures(1, &target);
    gl.delete_program(drawn);
    seen
}

/// Fills one layer far behind in all sizes and looks at it.
fn right(astc: bool) -> bool {
    let gl = gl();
    let (bound, mut id) = (gl.number(0x8C1D) as u32, 0);
    gl.gen_textures(1, &mut id);
    gl.bind_texture(ARRAY, id);
    gl.tex_parameteri(ARRAY, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR as i32);
    gl.tex_parameteri(ARRAY, GL_TEXTURE_MAG_FILTER, GL_LINEAR as i32);
    let block = super::write([COLOUR; 2], [0; 16], true, true);
    for level in 0..LEVELS {
        let side = SIDE >> level;
        if astc {
            let data = block.repeat((side as usize).div_ceil(4).pow(2));
            let size = data.len() as i32;
            gl.compressed_tex_image_3d(ARRAY, level, super::KIND, side, side, LAYERS, 0, size * LAYERS, null());
            gl.compressed_tex_sub_image_3d(ARRAY, level, 0, 0, LAYERS - 1, side, side, 1, super::KIND, size, data.as_ptr().cast());
        } else {
            let data = COLOUR.repeat((side * side) as usize);
            gl.tex_image_3d(ARRAY, level, forger_platform::gl::RGBA8 as i32, side, side, LAYERS, 0, GL_RGBA, GL_UNSIGNED_BYTE, null());
            gl.tex_sub_image_3d(ARRAY, level, 0, 0, LAYERS - 1, side, side, 1, GL_RGBA, GL_UNSIGNED_BYTE, data.as_ptr().cast());
        }
    }
    let seen = [0, 2, LEVELS - 1].map(|level| colour(LAYERS - 1, level));
    gl.bind_texture(ARRAY, bound);
    gl.delete_textures(1, &id);
    let mut errors = Vec::new();
    loop {
        match gl.get_error() {
            0 => break,
            error => errors.push(error),
        }
    }
    let right = seen.iter().all(|s| s.iter().zip(COLOUR).all(|(a, b)| a.abs_diff(b) < 6));
    forger_platform::say!("layers {}: {} {seen:?} {errors:x?}", if astc { "as ASTC" } else { "of pictures" }, if right { "right" } else { "wrong" });
    right
}

pub fn shows() -> bool {
    right(true)
}

/// Without them the game paints its materials into one large picture.
pub fn layers() -> bool {
    thread_local!(static KNOWN: bool = right(false));
    KNOWN.with(|k| *k)
}
