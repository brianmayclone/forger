//! SMAA by Jorge Jimenez, Jose I. Echevarria, Belen Masia, Fernando Navarro
//! and Diego Gutierrez, only its comments in plain ASCII, in `smaa/` with its licence. It finds the
//! shapes of edges in the finished picture and smooths along them.
//!
//! Its shaders have loops, which the compiler of anyOS does not know.

use std::cell::RefCell;
use std::ptr::null;

use crate::constants::*;
use crate::gl;
use forger_platform::gl as raw;

const RG8: i32 = 0x822B;
const R8: i32 = 0x8229;
const RG: u32 = 0x8227;
const RED: u32 = 0x1903;

#[cfg(not(target_family = "wasm"))]
const HEAD: &str = "#version 330 core\n";
#[cfg(target_family = "wasm")]
const HEAD: &str = "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\n";

const LIBRARY: &str = include_str!("smaa/SMAA.hlsl");

/// Rows of pictures go down, as SMAA wants it. The three corners cover all
/// and turn the way the layer takes for the front.
const VERTEX: &str = "
uniform vec4 uSize;
out vec2 vAt;
out vec2 vPoint;
out vec4 vOff0;
out vec4 vOff1;
out vec4 vOff2;
void main() {
    vAt = vec2(gl_VertexID == 2 ? 2.0 : 0.0, gl_VertexID == 1 ? 2.0 : 0.0);
    vPoint = vAt * uSize.zw;
    gl_Position = vec4(vAt * 2.0 - 1.0, 0.0, 1.0);
    vec4 offset[3];
    offset[0] = vec4(0.0);
    offset[1] = vec4(0.0);
    offset[2] = vec4(0.0);
#if PASS == 0
    SMAAEdgeDetectionVS(vAt, offset);
#elif PASS == 1
    SMAABlendingWeightCalculationVS(vAt, vPoint, offset);
#else
    SMAANeighborhoodBlendingVS(vAt, offset[0]);
#endif
    vOff0 = offset[0];
    vOff1 = offset[1];
    vOff2 = offset[2];
}
";

const FRAGMENT: &str = "
uniform vec4 uSize;
uniform sampler2D uFirst;
uniform sampler2D uSecond;
uniform sampler2D uThird;
in vec2 vAt;
in vec2 vPoint;
in vec4 vOff0;
in vec4 vOff1;
in vec4 vOff2;
out vec4 color;
void main() {
#if PASS == 0
    vec4 offset[3];
    offset[0] = vOff0;
    offset[1] = vOff1;
    offset[2] = vOff2;
    color = vec4(SMAAColorEdgeDetectionPS(vAt, offset, uFirst), 0.0, 1.0);
#elif PASS == 1
    vec4 offset[3];
    offset[0] = vOff0;
    offset[1] = vOff1;
    offset[2] = vOff2;
    color = SMAABlendingWeightCalculationPS(vAt, vPoint, offset, uFirst, uSecond, uThird, vec4(0.0));
#else
    color = vec4(SMAANeighborhoodBlendingPS(vAt, vOff0, uFirst, uSecond).rgb, 1.0);
#endif
}
";

struct Smaa {
    programs: [u32; 3],
    /// Tables of its authors: areas under edges, and lengths of steps.
    tables: [u32; 2],
    /// Edges and weights.
    framebuffers: [u32; 2],
    textures: [u32; 2],
    size: [u32; 2],
}

fn texture(filter: u32) -> u32 {
    let mut id = 0;
    gl().gen_textures(1, &mut id);
    gl().bind_texture(GL_TEXTURE_2D, id);
    for (key, value) in [(GL_TEXTURE_MIN_FILTER, filter), (GL_TEXTURE_MAG_FILTER, filter), (GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE), (GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE)] {
        gl().tex_parameteri(GL_TEXTURE_2D, key, value as i32);
    }
    id
}

fn program(pass: usize) -> Option<u32> {
    let program = crate::create_program();
    for (kind, body) in [(GL_VERTEX_SHADER, VERTEX), (GL_FRAGMENT_SHADER, FRAGMENT)] {
        let vertex = (kind == GL_VERTEX_SHADER) as u8;
        let source = format!("{HEAD}#define PASS {pass}\n#define SMAA_GLSL_3 1\n#define SMAA_PRESET_HIGH 1\n#define SMAA_RT_METRICS uSizeOf\n#define SMAA_INCLUDE_VS {vertex}\n#define SMAA_INCLUDE_PS {}\nuniform vec4 uSizeOf;\n{LIBRARY}\n{}", 1 - vertex, body.replace("uSize.", "uSizeOf.").replace("uniform vec4 uSize;\n", ""));
        let shader = gl().create_shader(kind);
        gl().shader_source(shader, 1, &source.as_ptr().cast(), &(source.len() as i32));
        gl().compile_shader(shader);
        if !crate::get_shader_compile_status(shader) {
            forger_platform::say!("SMAA {pass} is not for this card: {}", crate::get_shader_info_log(shader));
            return None;
        }
        gl().attach_shader(program, shader);
        gl().delete_shader(shader);
    }
    crate::link_program(program);
    crate::get_program_link_status(program).then_some(program)
}

impl Smaa {
    fn new() -> Option<Self> {
        let programs = [program(0)?, program(1)?, program(2)?];
        let table = |filter, internal, format, w, h, data: &[u8]| {
            let id = texture(filter);
            gl().tex_image_2d(GL_TEXTURE_2D, 0, internal, w, h, 0, format, GL_UNSIGNED_BYTE, data.as_ptr().cast());
            id
        };
        let tables = [table(GL_LINEAR, RG8, RG, 160, 560, include_bytes!("smaa/area.bin")), table(GL_NEAREST, R8, RED, 64, 16, include_bytes!("smaa/search.bin"))];
        let textures = [texture(GL_LINEAR), texture(GL_LINEAR)];
        let mut framebuffers = [0; 2];
        gl().gen_framebuffers(2, framebuffers.as_mut_ptr());
        Some(Self { programs, tables, framebuffers, textures, size: [0; 2] })
    }

    fn fit(&mut self, size: [u32; 2]) {
        if std::mem::replace(&mut self.size, size) == size {
            return;
        }
        for (&framebuffer, &id) in self.framebuffers.iter().zip(&self.textures) {
            gl().bind_texture(GL_TEXTURE_2D, id);
            gl().tex_image_2d(GL_TEXTURE_2D, 0, raw::RGBA8 as i32, size[0] as i32, size[1] as i32, 0, GL_RGBA, GL_UNSIGNED_BYTE, null());
            gl().bind_framebuffer(GL_FRAMEBUFFER, framebuffer);
            gl().framebuffer_texture_2d(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, id, 0);
        }
    }

    fn draw(&self, pass: usize, inputs: &[u32]) {
        let gl = gl();
        gl.use_program(self.programs[pass]);
        for (i, (&id, name)) in inputs.iter().zip([c"uFirst", c"uSecond", c"uThird"]).enumerate() {
            gl.active_texture(GL_TEXTURE0 + i as u32);
            gl.bind_texture(GL_TEXTURE_2D, id);
            gl.uniform1i(gl.get_uniform_location(self.programs[pass], name.as_ptr()), i as i32);
        }
        let [w, h] = self.size.map(|v| v as f32);
        gl.uniform4f(gl.get_uniform_location(self.programs[pass], c"uSizeOf".as_ptr()), 1.0 / w, 1.0 / h, w, h);
        gl.draw_arrays(GL_TRIANGLES, 0, 3);
        gl.active_texture(GL_TEXTURE0);
    }
}

thread_local! {
    static SMAA: RefCell<Option<Option<Smaa>>> = const { RefCell::new(None) };
}

/// Whether this card has SMAA. The first question builds it.
pub fn smaa_ready() -> bool {
    SMAA.with(|s| s.borrow_mut().get_or_insert_with(Smaa::new).is_some())
}

/// Smooth a finished picture into the window, which has the same size.
/// Needs depth and blending off. False if this card does not have it.
pub fn smaa(picture: u32, size: [u32; 2]) -> bool {
    SMAA.with(|s| {
        let mut s = s.borrow_mut();
        let Some(s) = s.get_or_insert_with(Smaa::new).as_mut() else { return false };
        s.fit(size);
        crate::viewport(0, 0, size[0] as i32, size[1] as i32);
        for (pass, inputs) in [&[picture][..], &[s.textures[0], s.tables[0], s.tables[1]]].into_iter().enumerate() {
            gl().bind_framebuffer(GL_FRAMEBUFFER, s.framebuffers[pass]);
            // Its first pass leaves out points without edges.
            gl().clear_color(0.0, 0.0, 0.0, 0.0);
            gl().clear(GL_COLOR_BUFFER_BIT);
            s.draw(pass, inputs);
        }
        crate::bind_framebuffer(GL_FRAMEBUFFER, 0);
        s.draw(2, &[picture, s.textures[1]]);
        true
    })
}
