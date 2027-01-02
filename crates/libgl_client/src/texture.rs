use std::cell::Cell;
use std::ptr::null;

use crate::{astc, blocks, constants::*, gl};
use forger_platform::gl::ES;

const DEPTH_COMPONENT24: i32 = 0x81A6;
const HALF_FLOAT: u32 = 0x140B;

pub fn gen_textures(n: i32, ids: &mut [u32]) {
    gl().gen_textures(n.min(ids.len() as i32), ids.as_mut_ptr());
}
pub fn delete_textures(ids: &[u32]) {
    gl().delete_textures(ids.len() as i32, ids.as_ptr());
}
pub fn bind_texture(target: GLenum, id: u32) {
    // TEMPORARY: what the card has of the materials.
    #[cfg(target_os = "android")]
    if target == GL_TEXTURE_2D_ARRAY && id == 0 && std::env::var_os("FORGER_TELL").is_some() {
        thread_local!(static LEFT: Cell<i32> = const { Cell::new(60) });
        if LEFT.replace(LEFT.get() - 1) > 0 {
            let seen: Vec<_> = [(1, 0), (1, 3), (2, 0), (2, 2), (5, 0), (5, 1)].map(|(l, v)| astc::probe::colour(l, v)).into();
            forger_platform::say!("array {}: {seen:?}", gl().number(0x8C1D));
        }
    }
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
    let (internal, kind) = match format {
        GL_DEPTH_COMPONENT => (DEPTH_COMPONENT24, GL_UNSIGNED_INT),
        // OpenGL ES wants the kind that belongs to the texture even without content.
        _ if ES && internal == GL_RGBA16F => (internal as i32, HALF_FLOAT),
        _ => (internal as i32, GL_UNSIGNED_BYTE),
    };
    gl().tex_image_2d(GL_TEXTURE_2D, 0, internal, w, h, 0, format, kind, null());
}

/// Whether the driver itself reads BC7. macOS offers OpenGL without it.
fn reads_bc7() -> bool {
    thread_local! {
        static KNOWN: Cell<Option<bool>> = const { Cell::new(None) };
    }
    KNOWN.get().unwrap_or_else(|| {
        let gl = gl();
        // In OpenGL ES only the extension counts.
        let version = if ES { 0 } else { gl.number(0x821B) * 10 + gl.number(0x821C) };
        let reads = std::env::var_os("FORGER_NO_BC7").is_none()
            && (version >= 42 || gl.has_extension("GL_ARB_texture_compression_bptc") || gl.has_extension("GL_EXT_texture_compression_bptc"));
        if !reads {
            forger_platform::say!("no BC7 in this driver, unpacking the materials");
        }
        KNOWN.set(Some(reads));
        reads
    })
}

/// Phones and tablets read ASTC, which is as small as BC7.
fn reads_astc() -> bool {
    thread_local!(static KNOWN: bool = ES && !reads_bc7() && std::env::var_os("FORGER_NO_ASTC").is_none() && gl().has_extension("GL_KHR_texture_compression_astc_ldr") && astc::probe::shows());
    KNOWN.with(|k| *k)
}

/// What the driver gets for a format that it does not read, block by block.
fn exchanged(format: GLenum, data: Option<&[u8]>) -> (GLenum, Option<std::borrow::Cow<'_, [u8]>>) {
    if format == GL_COMPRESSED_RGBA_BPTC_UNORM_EXT && !reads_bc7() {
        (astc::KIND, data.map(|d| astc::from_bc7(d).into()))
    } else {
        (format, data.map(|d| d.into()))
    }
}

/// Every OpenGL reads BC5, OpenGL ES says whether it does.
fn reads_bc5() -> bool {
    !ES || gl().has_extension("GL_EXT_texture_compression_rgtc")
}

/// BC7 is always there, if need be this crate unpacks it. The rest belongs
/// to OpenGL 3.3 except for S3TC, which every desktop driver has.
pub fn has_extension(name: &str) -> bool {
    match name {
        #[cfg(target_os = "android")]
        "GL_EXT_texture_array" => astc::probe::layers(),
        "GL_EXT_texture_array" | "GL_EXT_texture_compression_rgtc" | "GL_EXT_texture_compression_bptc" => true,
        // Not one of OpenGL: the game leaves out what takes a processor too
        // long. FORGER_RELIEF=on shows it all the same, for pictures of tests.
        "FORGER_drawn_by_processor" => crate::shadow::by_processor() && std::env::var_os("FORGER_RELIEF").is_none(),
        // Neither: whether a phone is strong enough for the finest pictures.
        #[cfg(target_os = "android")]
        "FORGER_mighty" => forger_platform::window::mighty(),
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

const RG: GLenum = 0x8227;
const RG8: i32 = 0x822B;
type Unpack = fn(&[u8], usize, usize) -> Vec<u8>;

/// How to unpack a format that the driver does not read, and what comes out.
fn unpacks(format: GLenum) -> Option<(Unpack, i32, GLenum)> {
    match format {
        GL_COMPRESSED_RGBA_BPTC_UNORM_EXT if !reads_bc7() && !reads_astc() => Some((blocks::unpack, forger_platform::gl::RGBA8 as i32, GL_RGBA)),
        GL_COMPRESSED_RED_GREEN_RGTC2_EXT if !reads_bc5() => Some((blocks::unpack_slopes, RG8, RG)),
        _ => None,
    }
}

/// Whether this device has 5 GB of memory or more.
fn roomy() -> bool {
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let all = text.lines().find_map(|l| l.strip_prefix("MemTotal:")?.split_whitespace().next()?.parse::<u64>().ok());
    all.is_some_and(|kb| kb > 5_000_000)
}

/// A level of the bound array, layer after layer. Without data it is empty.
pub fn tex_array_image(level: i32, format: GLenum, size: [i32; 3], data: Option<&[u8]>) {
    let Some(all) = bytes(size, format).filter(|n| data.is_none_or(|d| d.len() == *n)) else { return };
    let [w, h, layers] = size;
    if cfg!(target_os = "android") && level == 0 {
        // Errors of others would count as no room for this one.
        let mut old = 0;
        while old < 9 && gl().get_error() != 0 {
            old += 1;
        }
        if old > 0 {
            forger_platform::say!("{old} errors of OpenGL before the layers");
        }
    }
    // The largest ones only where there is room. The game asks for the smaller
    // ones after an error, as in browsers on phones.
    if cfg!(target_os = "android") && level == 0 && w >= 512 && (format == GL_COMPRESSED_RGBA_BPTC_UNORM_EXT && unpacks(format).is_some() || !roomy()) {
        crate::state::REFUSED.set(true);
        return;
    }
    let plain = |data: Option<&[u8]>, internal: i32, format: GLenum| {
        let data = data.map_or(null(), |d| d.as_ptr());
        gl().tex_image_3d(GL_TEXTURE_2D_ARRAY, level, internal, w, h, layers, 0, format, GL_UNSIGNED_BYTE, data.cast());
    };
    if format == GL_RGBA {
        plain(data, forger_platform::gl::RGBA8 as i32, GL_RGBA);
    } else if let Some((unpack, internal, format)) = unpacks(format) {
        plain(data.map(|d| unpack(d, w as usize, h as usize)).as_deref(), internal, format);
    } else {
        let (format, data) = exchanged(format, data);
        let data = data.as_deref().map_or(null(), |d| d.as_ptr());
        gl().compressed_tex_image_3d(GL_TEXTURE_2D_ARRAY, level, format, w, h, layers, 0, all as i32, data.cast());
    }
}

/// Replaces a part of a level, from `[x, y, layer]` on.
pub fn tex_array_sub_image(level: i32, [x, y, layer]: [i32; 3], size: [i32; 3], format: GLenum, data: &[u8]) {
    if bytes(size, format) != Some(data.len()) {
        return;
    }
    let [w, h, layers] = size;
    let plain = |data: &[u8], format: GLenum| {
        gl().tex_sub_image_3d(GL_TEXTURE_2D_ARRAY, level, x, y, layer, w, h, layers, format, GL_UNSIGNED_BYTE, data.as_ptr().cast());
    };
    if format == GL_RGBA {
        plain(data, format);
    } else if let Some((unpack, _, format)) = unpacks(format) {
        plain(&unpack(data, w as usize, h as usize), format);
    } else if let (format, Some(data)) = exchanged(format, Some(data)) {
        gl().compressed_tex_sub_image_3d(GL_TEXTURE_2D_ARRAY, level, x, y, layer, w, h, layers, format, data.len() as i32, data.as_ptr().cast());
    }
}
