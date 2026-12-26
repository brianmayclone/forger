//! The functions of OpenGL 3.3 the game draws with, loaded at run time.

#[cfg(not(target_family = "wasm"))]
use std::ffi::CStr;
use std::ffi::{c_char, c_void};

pub type Pointer = *const c_void;

#[cfg(not(target_family = "wasm"))]
macro_rules! functions {
    ($table:ident; $($name:ident = $symbol:tt ($($arg:ident: $type:ty),*) $(-> $result:ty)?;)*) => {
        pub struct $table {
            $($name: unsafe extern "system" fn($($type),*) $(-> $result)?,)*
        }

        impl $table {
            /// `find` looks a function up in the driver.
            ///
            /// # Safety
            /// `find` has to give functions of a current context, which has
            /// to stay current as long as they are used.
            pub unsafe fn load(find: impl Fn(&CStr) -> Pointer) -> Result<Self, String> {
                Ok(Self {
                    $($name: {
                        let symbol = std::ffi::CString::new($symbol).unwrap();
                        let found = find(&symbol);
                        if found.is_null() {
                            return Err(format!("the graphics driver has no {}", $symbol));
                        }
                        std::mem::transmute::<Pointer, unsafe extern "system" fn($($type),*) $(-> $result)?>(found)
                    },)*
                })
            }

            $(
                #[allow(clippy::too_many_arguments)]
                #[inline]
                pub fn $name(&self, $($arg: $type),*) $(-> $result)? {
                    // SAFETY: loaded from the current context, see `load`.
                    unsafe { (self.$name)($($arg),*) }
                }
            )*
        }
    };
}

/// In a browser `web/gl.js` has these functions.
#[cfg(target_family = "wasm")]
macro_rules! functions {
    ($table:ident; $($name:ident = $symbol:tt ($($arg:ident: $type:ty),*) $(-> $result:ty)?;)*) => {
        pub struct $table;

        impl $table {
            $(
                #[allow(clippy::too_many_arguments)]
                #[inline]
                pub fn $name(&self, $($arg: $type),*) $(-> $result)? {
                    #[link(wasm_import_module = "gl")]
                    extern "C" {
                        #[link_name = $symbol]
                        fn call($($arg: $type),*) $(-> $result)?;
                    }
                    // SAFETY: pointers are read and written as OpenGL does it.
                    unsafe { call($($arg),*) }
                }
            )*
        }
    };
}

#[cfg(not(target_family = "wasm"))]
pub mod sharing;

functions! { Gl;
    active_texture = "glActiveTexture"(unit: u32);
    attach_shader = "glAttachShader"(program: u32, shader: u32);
    bind_attrib_location = "glBindAttribLocation"(program: u32, index: u32, name: *const c_char);
    bind_buffer = "glBindBuffer"(target: u32, id: u32);
    bind_framebuffer = "glBindFramebuffer"(target: u32, id: u32);
    bind_texture = "glBindTexture"(target: u32, id: u32);
    bind_vertex_array = "glBindVertexArray"(id: u32);
    blend_func = "glBlendFunc"(src: u32, dst: u32);
    blend_func_separate = "glBlendFuncSeparate"(src: u32, dst: u32, src_alpha: u32, dst_alpha: u32);
    blit_framebuffer = "glBlitFramebuffer"(x0: i32, y0: i32, x1: i32, y1: i32, a0: i32, b0: i32, a1: i32, b1: i32, mask: u32, filter: u32);
    buffer_data = "glBufferData"(target: u32, size: isize, data: Pointer, usage: u32);
    check_framebuffer_status = "glCheckFramebufferStatus"(target: u32) -> u32;
    clear = "glClear"(mask: u32);
    clear_color = "glClearColor"(r: f32, g: f32, b: f32, a: f32);
    color_mask = "glColorMask"(r: u8, g: u8, b: u8, a: u8);
    compile_shader = "glCompileShader"(shader: u32);
    compressed_tex_image_2d = "glCompressedTexImage2D"(target: u32, level: i32, format: u32, w: i32, h: i32, border: i32, size: i32, data: Pointer);
    compressed_tex_image_3d = "glCompressedTexImage3D"(target: u32, level: i32, format: u32, w: i32, h: i32, d: i32, border: i32, size: i32, data: Pointer);
    compressed_tex_sub_image_2d = "glCompressedTexSubImage2D"(target: u32, level: i32, x: i32, y: i32, w: i32, h: i32, format: u32, size: i32, data: Pointer);
    compressed_tex_sub_image_3d = "glCompressedTexSubImage3D"(target: u32, level: i32, x: i32, y: i32, z: i32, w: i32, h: i32, d: i32, format: u32, size: i32, data: Pointer);
    create_program = "glCreateProgram"() -> u32;
    create_shader = "glCreateShader"(kind: u32) -> u32;
    cull_face = "glCullFace"(mode: u32);
    delete_buffers = "glDeleteBuffers"(n: i32, ids: *const u32);
    delete_framebuffers = "glDeleteFramebuffers"(n: i32, ids: *const u32);
    delete_program = "glDeleteProgram"(program: u32);
    delete_shader = "glDeleteShader"(shader: u32);
    delete_textures = "glDeleteTextures"(n: i32, ids: *const u32);
    depth_func = "glDepthFunc"(func: u32);
    depth_mask = "glDepthMask"(on: u8);
    disable = "glDisable"(cap: u32);
    disable_vertex_attrib_array = "glDisableVertexAttribArray"(index: u32);
    draw_arrays = "glDrawArrays"(mode: u32, first: i32, count: i32);
    draw_buffer = "glDrawBuffer"(buffer: u32);
    draw_elements = "glDrawElements"(mode: u32, count: i32, kind: u32, offset: Pointer);
    enable = "glEnable"(cap: u32);
    enable_vertex_attrib_array = "glEnableVertexAttribArray"(index: u32);
    finish = "glFinish"();
    flush = "glFlush"();
    framebuffer_texture_2d = "glFramebufferTexture2D"(target: u32, place: u32, kind: u32, id: u32, level: i32);
    front_face = "glFrontFace"(mode: u32);
    gen_buffers = "glGenBuffers"(n: i32, ids: *mut u32);
    gen_framebuffers = "glGenFramebuffers"(n: i32, ids: *mut u32);
    gen_textures = "glGenTextures"(n: i32, ids: *mut u32);
    gen_vertex_arrays = "glGenVertexArrays"(n: i32, ids: *mut u32);
    generate_mipmap = "glGenerateMipmap"(target: u32);
    get_attrib_location = "glGetAttribLocation"(program: u32, name: *const c_char) -> i32;
    get_buffer_sub_data = "glGetBufferSubData"(target: u32, offset: isize, size: isize, data: *mut c_void);
    get_error = "glGetError"() -> u32;
    get_integerv = "glGetIntegerv"(key: u32, out: *mut i32);
    get_program_info_log = "glGetProgramInfoLog"(program: u32, room: i32, len: *mut i32, text: *mut c_char);
    get_programiv = "glGetProgramiv"(program: u32, key: u32, out: *mut i32);
    get_shader_info_log = "glGetShaderInfoLog"(shader: u32, room: i32, len: *mut i32, text: *mut c_char);
    get_shaderiv = "glGetShaderiv"(shader: u32, key: u32, out: *mut i32);
    get_string = "glGetString"(key: u32) -> *const c_char;
    get_stringi = "glGetStringi"(key: u32, index: u32) -> *const c_char;
    get_uniform_location = "glGetUniformLocation"(program: u32, name: *const c_char) -> i32;
    link_program = "glLinkProgram"(program: u32);
    pixel_storei = "glPixelStorei"(key: u32, value: i32);
    read_buffer = "glReadBuffer"(buffer: u32);
    read_pixels = "glReadPixels"(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, out: *mut c_void);
    shader_source = "glShaderSource"(shader: u32, n: i32, texts: *const *const c_char, lens: *const i32);
    tex_image_2d = "glTexImage2D"(target: u32, level: i32, internal: i32, w: i32, h: i32, border: i32, format: u32, kind: u32, data: Pointer);
    tex_image_3d = "glTexImage3D"(target: u32, level: i32, internal: i32, w: i32, h: i32, d: i32, border: i32, format: u32, kind: u32, data: Pointer);
    tex_parameteri = "glTexParameteri"(target: u32, key: u32, value: i32);
    tex_sub_image_2d = "glTexSubImage2D"(target: u32, level: i32, x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, data: Pointer);
    tex_sub_image_3d = "glTexSubImage3D"(target: u32, level: i32, x: i32, y: i32, z: i32, w: i32, h: i32, d: i32, format: u32, kind: u32, data: Pointer);
    uniform1f = "glUniform1f"(at: i32, x: f32);
    uniform1i = "glUniform1i"(at: i32, x: i32);
    uniform2f = "glUniform2f"(at: i32, x: f32, y: f32);
    uniform3f = "glUniform3f"(at: i32, x: f32, y: f32, z: f32);
    uniform4f = "glUniform4f"(at: i32, x: f32, y: f32, z: f32, w: f32);
    uniform_matrix4fv = "glUniformMatrix4fv"(at: i32, n: i32, transpose: u8, value: *const f32);
    use_program = "glUseProgram"(program: u32);
    vertex_attrib_pointer = "glVertexAttribPointer"(index: u32, size: i32, kind: u32, normalized: u8, stride: i32, offset: Pointer);
    viewport = "glViewport"(x: i32, y: i32, w: i32, h: i32);
}

pub const BGRA: u32 = 0x80E1;
/// ARGB in the numbers of the processor.
pub const PACKED: u32 = 0x8367;
pub const RGBA8: u32 = 0x8058;
pub const TEXTURE_2D: u32 = 0x0DE1;
pub const TEXTURE_BINDING_2D: u32 = 0x8069;
pub const READ_FRAMEBUFFER: u32 = 0x8CA8;
pub const DRAW_FRAMEBUFFER: u32 = 0x8CA9;
pub const READ_FRAMEBUFFER_BINDING: u32 = 0x8CAA;
pub const DRAW_FRAMEBUFFER_BINDING: u32 = 0x8CA6;
pub const COLOR_ATTACHMENT0: u32 = 0x8CE0;
pub const COLOR_BUFFER_BIT: u32 = 0x4000;
pub const LINEAR: u32 = 0x2601;
pub const VENDOR: u32 = 0x1F00;
pub const RENDERER: u32 = 0x1F01;
pub const VERSION: u32 = 0x1F02;
pub const EXTENSIONS: u32 = 0x1F03;
pub const NUM_EXTENSIONS: u32 = 0x821D;

impl Gl {
    pub fn number(&self, key: u32) -> i32 {
        let mut out = 0;
        self.get_integerv(key, &mut out);
        out
    }

    #[cfg(target_family = "wasm")]
    pub fn text(&self, key: u32) -> String {
        #[link(wasm_import_module = "gl")]
        extern "C" {
            fn text(key: u32, out: *mut u8, room: usize) -> usize;
        }
        let mut out = vec![0; 256];
        // SAFETY: writes no more than there is room.
        let len = unsafe { text(key, out.as_mut_ptr(), out.len()) };
        out.truncate(len);
        String::from_utf8_lossy(&out).into_owned()
    }

    /// Browsers name them without the prefix.
    #[cfg(target_family = "wasm")]
    pub fn has_extension(&self, name: &str) -> bool {
        #[link(wasm_import_module = "gl")]
        extern "C" {
            fn has_extension(name: *const u8, len: usize) -> u32;
        }
        // SAFETY: only reads the name.
        unsafe { has_extension(name.as_ptr(), name.len()) != 0 }
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn text(&self, key: u32) -> String {
        owned(self.get_string(key))
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn has_extension(&self, name: &str) -> bool {
        (0..self.number(NUM_EXTENSIONS) as u32).any(|i| owned(self.get_stringi(EXTENSIONS, i)) == name)
    }
}

#[cfg(not(target_family = "wasm"))]
fn owned(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: the driver gives texts that end with a zero.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}
