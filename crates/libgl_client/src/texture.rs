use std::cell::Cell;
use std::ptr::null;

use crate::{blocks, constants::*, gl};

const DEPTH_COMPONENT24: i32 = 0x81A6;

pub fn gen_textures(n: i32, ids: &mut [u32]) {
    gl().gen_textures(n.min(ids.len() as i32), ids.as_mut_ptr());
}
pub fn delete_textures(ids: &[u32]) {
    gl().delete_textures(ids.len() as i32, ids.as_ptr());
}
pub fn bind_texture(target: GLenum, id: u32) {
    gl().bind_texture(target, id);
}
pub fn active_texture(unit: GLenum) {
    gl().active_texture(unit);
}
pub fn tex_parameteri(target: GLenum, key: GLenum, value: i32) {
    gl().tex_parameteri(target, key, value);
}
pub fn generate_mipmap(target: GLenum) {
    gl().generate_mipmap(target);
}

#[allow(clippy::too_many_arguments)]
pub fn tex_image_2d(target: GLenum, level: i32, internal: i32, w: i32, h: i32, border: i32, format: GLenum, kind: GLenum, data: &[u8]) {
    gl().tex_image_2d(target, level, internal, w, h, border, format, kind, data.as_ptr().cast());
}

pub fn tex_sub_image_2d(target: GLenum, level: i32, [x, y]: [i32; 2], [w, h]: [i32; 2], format: GLenum, kind: GLenum, data: &[u8]) {
    gl().tex_sub_image_2d(target, level, x, y, w, h, format, kind, data.as_ptr().cast());
}

/// A texture without content, to draw into.
pub fn tex_storage_2d(internal: GLenum, format: GLenum, w: i32, h: i32) {
    let (internal, kind) = if format == GL_DEPTH_COMPONENT { (DEPTH_COMPONENT24, GL_UNSIGNED_INT) } else { (internal as i32, GL_UNSIGNED_BYTE) };
    gl().tex_image_2d(GL_TEXTURE_2D, 0, internal, w, h, 0, format, kind, null());
}

/// Whether the driver itself reads BC7. macOS offers OpenGL without it.
fn reads_bc7() -> bool {
    thread_local! {
        static KNOWN: Cell<Option<bool>> = const { Cell::new(None) };
    }
    KNOWN.get().unwrap_or_else(|| {
        let gl = gl();
        let version = gl.number(0x821B) * 10 + gl.number(0x821C);
        let reads = std::env::var_os("FORGER_NO_BC7").is_none()
            && (version >= 42 || gl.has_extension("GL_ARB_texture_compression_bptc") || gl.has_extension("GL_EXT_texture_compression_bptc"));
        if !reads {
            forger_platform::say!("no BC7 in this driver, unpacking the materials");
        }
        KNOWN.set(Some(reads));
        reads
    })
}

/// BC7 is always there, if need be this crate unpacks it. The rest belongs
/// to OpenGL 3.3 except for S3TC, which every desktop driver has.
pub fn has_extension(name: &str) -> bool {
    match name {
        "GL_EXT_texture_array" | "GL_EXT_texture_compression_rgtc" | "GL_EXT_texture_compression_bptc" => true,
        _ => gl().has_extension(name),
    }
}

/// Bytes of a picture in a format, nothing for impossible sizes.
fn bytes([w, h, layers]: [i32; 3], format: GLenum) -> Option<usize> {
    let (side, each) = match format {
        GL_RGBA => (1, 4),
        GL_COMPRESSED_RGB_S3TC_DXT1_EXT | GL_COMPRESSED_RGBA_S3TC_DXT1_EXT => (4, 8),
        _ => (4, 16),
    };
    let along = |v: i32| usize::try_from(v).ok().filter(|v| *v > 0).map(|v| v.div_ceil(side));
    Some(along(w)? * along(h)? * usize::try_from(layers).ok().filter(|l| *l > 0)? * each)
}

fn unpacks(format: GLenum) -> bool {
    format == GL_COMPRESSED_RGBA_BPTC_UNORM_EXT && !reads_bc7()
}

/// A level of the bound array, layer after layer. Without data it is empty.
pub fn tex_array_image(level: i32, format: GLenum, size: [i32; 3], data: Option<&[u8]>) {
    let Some(all) = bytes(size, format).filter(|n| data.is_none_or(|d| d.len() == *n)) else { return };
    let [w, h, layers] = size;
    let plain = |data: Option<&[u8]>| {
        let data = data.map_or(null(), |d| d.as_ptr());
        gl().tex_image_3d(GL_TEXTURE_2D_ARRAY, level, forger_platform::gl::RGBA8 as i32, w, h, layers, 0, GL_RGBA, GL_UNSIGNED_BYTE, data.cast());
    };
    if format == GL_RGBA {
        plain(data);
    } else if unpacks(format) {
        plain(data.map(|d| blocks::unpack(d, w as usize, h as usize)).as_deref());
    } else {
        let data = data.map_or(null(), |d| d.as_ptr());
        gl().compressed_tex_image_3d(GL_TEXTURE_2D_ARRAY, level, format, w, h, layers, 0, all as i32, data.cast());
    }
}

/// Replaces a part of a level, from `[x, y, layer]` on.
pub fn tex_array_sub_image(level: i32, [x, y, layer]: [i32; 3], size: [i32; 3], format: GLenum, data: &[u8]) {
    if bytes(size, format) != Some(data.len()) {
        return;
    }
    let [w, h, layers] = size;
    let plain = |data: &[u8]| {
        gl().tex_sub_image_3d(GL_TEXTURE_2D_ARRAY, level, x, y, layer, w, h, layers, GL_RGBA, GL_UNSIGNED_BYTE, data.as_ptr().cast());
    };
    if format == GL_RGBA {
        plain(data);
    } else if unpacks(format) {
        plain(&blocks::unpack(data, w as usize, h as usize));
    } else {
        gl().compressed_tex_sub_image_3d(GL_TEXTURE_2D_ARRAY, level, x, y, layer, w, h, layers, format, data.len() as i32, data.as_ptr().cast());
    }
}
