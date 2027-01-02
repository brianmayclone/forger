//! Shaders: the game writes GLSL ES 1.00, OpenGL 3.3 wants GLSL 3.30 and
//! OpenGL ES, in browsers and from ANGLE, wants GLSL ES 3.00.

use std::ffi::{c_char, CString};

use crate::{constants::*, gl};

/// Names that ES leaves free and the desktop does not.
const TAKEN: [&str; 30] = [
    "flat", "smooth", "noperspective", "centroid", "patch", "sample", "layout", "texture", "common", "partition", "active", "filter",
    "long", "short", "double", "half", "fixed", "class",
    "input", "output", "buffer", "shared", "resource", "precise", "invariant", "unsigned", "switch", "case", "default", "uint",
];

fn word(name: &str, vertex: bool) -> String {
    match name {
        "attribute" => "in".into(),
        // With several samples a point may lie beside the triangle. Then the
        // value comes from inside, or pictures would be read past their edge.
        "varying" => if vertex { "centroid out" } else { "centroid in" }.into(),
        "texture2D" | "texture2DArray" => "texture".into(),
        "texture2DLod" | "texture2DLodEXT" => "textureLod".into(),
        "gl_FragColor" => "forgerColor".into(),
        // Runs inside the main function below.
        "main" if vertex => "forgerMain".into(),
        _ if TAKEN.contains(&name) => format!("forger_{name}"),
        _ => name.into(),
    }
}

const HEAD: &str = if forger_platform::gl::ES {
    "#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2D;\nprecision highp sampler2DArray;\n"
} else {
    "#version 330 core\n"
};

/// Changes the words and leaves everything between them.
fn translate(source: &str, vertex: bool) -> String {
    let mut out = String::from(HEAD);
    if !vertex {
        out += "out vec4 forgerColor;\n";
    }
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut rest = source;
    let mut inputs = 0;
    while let Some(first) = rest.chars().next() {
        let split = rest.find(|c| part(c) != part(first)).unwrap_or(rest.len());
        let (now, next) = rest.split_at(split);
        // Land, water, its shore and ice share the numbers of their corners.
        // A driver may count in any order, Apple begins with the last.
        if vertex && now == "attribute" {
            out += &format!("layout(location = {inputs}) ");
            inputs += 1;
        }
        if part(first) { out += &word(now, vertex) } else { out += now }
        rest = next;
    }
    if vertex {
        out += "\nvoid main() {\n    forgerMain();\n    gl_Position.y = -gl_Position.y;\n}\n";
    }
    out
}

pub fn create_shader(kind: GLenum) -> u32 {
    gl().create_shader(kind)
}
pub fn delete_shader(shader: u32) {
    gl().delete_shader(shader);
}
pub fn shader_source(shader: u32, source: &str) {
    const SHADER_TYPE: u32 = 0x8B4F;
    let mut kind = 0;
    gl().get_shaderiv(shader, SHADER_TYPE, &mut kind);
    let source = translate(source, kind as u32 == GL_VERTEX_SHADER);
    gl().shader_source(shader, 1, &source.as_ptr().cast(), &(source.len() as i32));
}
pub fn compile_shader(shader: u32) {
    gl().compile_shader(shader);
}
pub fn get_shader_compile_status(shader: u32) -> bool {
    let mut done = 0;
    gl().get_shaderiv(shader, GL_COMPILE_STATUS, &mut done);
    done != 0
}
pub fn get_shader_info_log(shader: u32) -> String {
    log(|room, len, text| gl().get_shader_info_log(shader, room, len, text))
}

fn log(read: impl Fn(i32, *mut i32, *mut c_char)) -> String {
    let (mut text, mut len) = (vec![0u8; 4096], 0);
    read(text.len() as i32, &mut len, text.as_mut_ptr().cast());
    text.truncate(len.max(0) as usize);
    String::from_utf8_lossy(&text).into_owned()
}

pub fn create_program() -> u32 {
    gl().create_program()
}
pub fn delete_program(program: u32) {
    gl().delete_program(program);
}
pub fn attach_shader(program: u32, shader: u32) {
    gl().attach_shader(program, shader);
}
pub fn link_program(program: u32) {
    gl().link_program(program);
    if !get_program_link_status(program) {
        forger_platform::say!("a program does not link: {}", log(|room, len, text| gl().get_program_info_log(program, room, len, text)));
    }
}
pub fn get_program_link_status(program: u32) -> bool {
    let mut done = 0;
    gl().get_programiv(program, GL_LINK_STATUS, &mut done);
    done != 0
}
pub fn use_program(program: u32) {
    gl().use_program(program);
}

fn name(name: &str) -> CString {
    CString::new(word(name, false)).unwrap_or_default()
}
pub fn get_uniform_location(program: u32, at: &str) -> i32 {
    gl().get_uniform_location(program, name(at).as_ptr())
}
pub fn get_attrib_location(program: u32, at: &str) -> i32 {
    gl().get_attrib_location(program, name(at).as_ptr())
}
pub fn uniform1i(at: i32, x: i32) {
    gl().uniform1i(at, x);
}
pub fn uniform1f(at: i32, x: f32) {
    gl().uniform1f(at, x);
}
pub fn uniform2f(at: i32, x: f32, y: f32) {
    gl().uniform2f(at, x, y);
}
pub fn uniform3f(at: i32, x: f32, y: f32, z: f32) {
    gl().uniform3f(at, x, y, z);
}
pub fn uniform4f(at: i32, x: f32, y: f32, z: f32, w: f32) {
    gl().uniform4f(at, x, y, z, w);
}
pub fn uniform_matrix4fv(at: i32, transpose: bool, value: &[f32; 16]) {
    gl().uniform_matrix4fv(at, 1, transpose as u8, value.as_ptr());
}

#[cfg(test)]
mod tests {
    use super::translate;

    #[test]
    fn words_change_and_the_rest_stays() {
        let out = translate("varying vec2 flat;\nvoid main() { gl_FragColor = texture2D(uMap, flat) * 1.0; }", false);
        assert!(out.contains("centroid in vec2 forger_flat;\nvoid main() { forgerColor = texture(uMap, forger_flat) * 1.0; }"), "{out}");
    }

    #[test]
    fn vertices_are_turned_over() {
        let out = translate("attribute vec3 aAt;\nvarying float vX;\nvoid main() { vX = aAt.x; }", true);
        assert!(out.contains("layout(location = 0) in vec3 aAt;\ncentroid out float vX;\nvoid forgerMain() {"), "{out}");
        assert!(out.ends_with("gl_Position.y = -gl_Position.y;\n}\n"));
    }

    #[test]
    fn corners_have_the_same_numbers_everywhere() {
        let land = translate("attribute vec3 aPosition;\nattribute vec2 aTexCoord;\nattribute float aLight;\n", true);
        let water = translate("attribute vec3 aPosition;\nattribute vec2 aTexCoord;\n", true);
        for out in [&land, &water] {
            assert!(out.contains("layout(location = 0) in vec3 aPosition;\nlayout(location = 1) in vec2 aTexCoord;"), "{out}");
        }
        assert!(land.contains("layout(location = 2) in float aLight;"), "{land}");
    }
}
