//! OpenGL ES 3 from the driver. Android takes the surface away whenever the
//! game is out of sight. The context stays, with everything that is in it, and
//! holds on to a surface of one point meanwhile.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::{null, null_mut};

use crate::gl::{self, sharing::Sharing, Gl, Pointer};

pub type Window = *mut c_void;
type Handle = *mut c_void;

#[link(name = "EGL")]
extern "C" {
    fn eglGetDisplay(native: Handle) -> Handle;
    fn eglInitialize(display: Handle, major: *mut c_int, minor: *mut c_int) -> u32;
    fn eglChooseConfig(display: Handle, wanted: *const c_int, configs: *mut Handle, room: c_int, found: *mut c_int) -> u32;
    fn eglGetConfigAttrib(display: Handle, config: Handle, key: c_int, out: *mut c_int) -> u32;
    fn eglCreateContext(display: Handle, config: Handle, share: Handle, wanted: *const c_int) -> Handle;
    fn eglCreatePbufferSurface(display: Handle, config: Handle, wanted: *const c_int) -> Handle;
    fn eglCreateWindowSurface(display: Handle, config: Handle, window: Window, wanted: *const c_int) -> Handle;
    fn eglDestroySurface(display: Handle, surface: Handle) -> u32;
    fn eglMakeCurrent(display: Handle, draw: Handle, read: Handle, context: Handle) -> u32;
    fn eglSwapBuffers(display: Handle, surface: Handle) -> u32;
    fn eglSwapInterval(display: Handle, interval: c_int) -> u32;
    fn eglQuerySurface(display: Handle, surface: Handle, key: c_int, out: *mut c_int) -> u32;
    fn eglGetError() -> c_int;
    fn eglGetProcAddress(name: *const c_char) -> Pointer;
}

#[link(name = "android")]
extern "C" {
    pub fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> Window;
    pub fn ANativeWindow_release(window: Window);
    fn ANativeWindow_setBuffersGeometry(window: Window, width: i32, height: i32, format: i32) -> i32;
}

const NONE: c_int = 0x3038;
const CONTEXT_LOST: c_int = 0x300E;

pub struct Context {
    display: Handle,
    config: Handle,
    context: Handle,
    tiny: Handle,
    surface: Handle,
    window: Window,
    pub gl: &'static Gl,
    pub sharing: Option<&'static Sharing>,
    above: Option<crate::above::Above>,
}

fn failed(what: &str) -> String {
    // SAFETY: only reads a number.
    format!("{what}: EGL error 0x{:X}", unsafe { eglGetError() })
}

fn find(name: &CStr) -> Pointer {
    // Older drivers give only extensions by eglGetProcAddress.
    // SAFETY: names that end with a zero. The library stays loaded.
    unsafe {
        let library = libc::dlopen(c"libGLESv3.so".as_ptr(), libc::RTLD_NOW);
        let found = if library.is_null() { null_mut() } else { libc::dlsym(library, name.as_ptr()) };
        if found.is_null() { eglGetProcAddress(name.as_ptr()) } else { found }
    }
}

impl Context {
    pub fn open() -> Result<Self, String> {
        // SAFETY: EGL gets lists that end with NONE and places for what it
        // writes, all in the thread of the game.
        unsafe {
            let display = eglGetDisplay(null_mut());
            if eglInitialize(display, null_mut(), null_mut()) == 0 {
                return Err(failed("no display"));
            }
            // ES 3, for windows and off the screen, eight bits per colour.
            let wanted = [0x3040, 0x40, 0x3033, 0x5, 0x3024, 8, 0x3023, 8, 0x3022, 8, NONE];
            let (mut config, mut n) = (null_mut(), 0);
            if eglChooseConfig(display, wanted.as_ptr(), &mut config, 1, &mut n) == 0 || n < 1 {
                return Err(failed("no OpenGL ES 3"));
            }
            let context = eglCreateContext(display, config, null_mut(), [0x3098, 3, NONE].as_ptr());
            if context.is_null() {
                return Err(failed("no context"));
            }
            let tiny = eglCreatePbufferSurface(display, config, [0x3057, 1, 0x3056, 1, NONE].as_ptr());
            if eglMakeCurrent(display, tiny, tiny, context) == 0 {
                return Err(failed("no current context"));
            }
            let gl: &'static Gl = Box::leak(Box::new(Gl::load(find)?));
            crate::say!("graphics: {} | {} | {}", gl.text(gl::VENDOR), gl.text(gl::RENDERER), gl.text(gl::VERSION));
            Ok(Self { display, config, context, tiny, surface: null_mut(), window: null_mut(), gl, sharing: None, above: None })
        }
    }

    /// Draws into this window from now on. Takes the reference over.
    pub fn take(&mut self, window: Window) {
        self.let_go();
        // SAFETY: the window is ours until `let_go`.
        unsafe {
            let mut format = 0;
            eglGetConfigAttrib(self.display, self.config, 0x302E, &mut format);
            ANativeWindow_setBuffersGeometry(window, 0, 0, format);
            self.window = window;
            self.surface = eglCreateWindowSurface(self.display, self.config, window, null());
            if self.surface.is_null() || eglMakeCurrent(self.display, self.surface, self.surface, self.context) == 0 {
                crate::say!("{}", failed("the picture has no surface"));
                return self.let_go();
            }
            eglSwapInterval(self.display, 1);
        }
    }

    /// The surface goes back to Android.
    pub fn let_go(&mut self) {
        // SAFETY: both were made by `take` and are forgotten here.
        unsafe {
            if !self.surface.is_null() {
                eglMakeCurrent(self.display, self.tiny, self.tiny, self.context);
                eglDestroySurface(self.display, self.surface);
            }
            if !self.window.is_null() {
                ANativeWindow_release(self.window);
            }
        }
        (self.surface, self.window) = (null_mut(), null_mut());
    }

    pub fn has_window(&self) -> bool {
        !self.surface.is_null()
    }

    fn size(&self) -> (i32, i32) {
        let [mut w, mut h] = [0; 2];
        // SAFETY: a surface of ours and places for two numbers.
        unsafe {
            eglQuerySurface(self.display, self.surface, 0x3057, &mut w);
            eglQuerySurface(self.display, self.surface, 0x3056, &mut h);
        }
        (w, h)
    }

    /// Shows `scene` and the canvas above it. False if Android has taken all
    /// graphics away, which only a new start brings back.
    pub fn show(&mut self, scene: u32, pixels: &[u32], size: (u32, u32), shot: Option<&mut (u32, Vec<u32>)>) -> bool {
        let gl = self.gl;
        let (ww, wh) = self.size();
        if pixels.is_empty() || pixels.len() != (size.0 * size.1) as usize || ww <= 0 || wh <= 0 {
            return true;
        }
        if self.above.is_none() {
            self.above = crate::above::Above::new(gl);
        }
        let Some(above) = &mut self.above else { return true };
        above.draw(gl, scene, pixels, size, (ww, wh));
        if let Some(shot) = shot {
            let old = gl.number(gl::READ_FRAMEBUFFER_BINDING) as u32;
            let mut all = vec![0u32; (ww * wh) as usize];
            gl.bind_framebuffer(gl::READ_FRAMEBUFFER, 0);
            gl.read_pixels(0, 0, ww, wh, gl::RGBA, gl::UNSIGNED_BYTE, all.as_mut_ptr().cast());
            gl.bind_framebuffer(gl::READ_FRAMEBUFFER, old);
            // Bytes R, G, B, A to ARGB, and the first row to the top.
            let rows = all.chunks_exact(ww as usize).rev().flatten().map(|p| u32::from_be(*p).rotate_right(8) | 0xFF00_0000);
            *shot = (ww as u32, rows.collect());
        }
        // SAFETY: the surface is current.
        unsafe { eglSwapBuffers(self.display, self.surface) != 0 || eglGetError() != CONTEXT_LOST }
    }
}
