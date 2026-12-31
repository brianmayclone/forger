//! macOS with ANGLE. Metal renders the game scene via EGL, and the final
//! composited canvas via the window's CAMetalLayer.
use crate::{
    egl::Scene,
    gl::{self, sharing::Sharing, Gl},
    presentation::Screen,
};
use khronos_egl as egl;
use raw_window_handle::HasWindowHandle;
use winit::{
    event_loop::ActiveEventLoop,
    window::{Window, WindowAttributes},
};

pub struct Context {
    pub gl: &'static Gl,
    pub sharing: Option<&'static Sharing>,
    screen: Screen,
    _scene: Scene,
}

impl Context {
    pub fn open(
        events: &ActiveEventLoop,
        window: WindowAttributes,
    ) -> Result<(Window, Self), String> {
        let window = events.create_window(window).map_err(|e| e.to_string())?;
        let handle = window.window_handle().map_err(|e| e.to_string())?.as_raw();
        let executable = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = executable
            .parent()
            .and_then(|p| p.parent())
            .ok_or("missing app bundle")?
            .join("Frameworks");
        const ANGLE: egl::Enum = 0x3202;
        const BACKEND: egl::Attrib = 0x3203;
        const METAL: egl::Attrib = 0x3489;
        // SAFETY: load only the packaged libraries. The static dispatch table
        // needs these symbols to remain loaded through process teardown.
        unsafe {
            let es = Box::leak(Box::new(
                libloading::Library::new(dir.join("libGLESv2.dylib")).map_err(|e| e.to_string())?,
            ));
            let api = Box::leak(Box::new(
                egl::DynamicInstance::<egl::EGL1_5>::load_required_from_filename(
                    dir.join("libEGL.dylib"),
                )
                .map_err(|e| e.to_string())?,
            ));
            let display = api
                .get_platform_display(
                    ANGLE,
                    egl::DEFAULT_DISPLAY,
                    &[BACKEND, METAL, egl::ATTRIB_NONE],
                )
                .map_err(|e| format!("ANGLE Metal display: {e}"))?;
            let scene = Scene::start(api, display)?;
            let gl = Box::leak(Box::new(Gl::load(|name| {
                if let Ok(symbol) = es.get::<gl::Pointer>(name.to_bytes_with_nul()) {
                    return *symbol;
                }
                name.to_str()
                    .ok()
                    .and_then(|s| api.get_proc_address(s))
                    .map_or(std::ptr::null(), |f| f as gl::Pointer)
            })?));
            let renderer = gl.text(gl::RENDERER);
            if !renderer.to_ascii_lowercase().contains("metal") {
                return Err(format!("expected ANGLE Metal, got {renderer}"));
            }
            crate::say!("Metal scene: {renderer} | {}", gl.text(gl::VERSION));
            let screen = Screen::open(handle)?;
            Ok((
                window,
                Self {
                    gl,
                    sharing: None,
                    screen,
                    _scene: scene,
                },
            ))
        }
    }

    pub fn close(self) {
        drop(self);
    }
    // The Metal layer takes its physical size on each frame.
    pub fn resize(&self, _: u32, _: u32) {}
    pub fn show(
        &mut self,
        pixels: &[u32],
        size: (u32, u32),
        window: (u32, u32),
        shot: Option<&mut Vec<u32>>,
    ) {
        if window.0 == 0 || window.1 == 0 {
            return;
        }
        if let Err(e) = self.screen.show(pixels, size, window, shot) {
            crate::say!("Metal could not present the picture: {e}");
        }
    }
}
