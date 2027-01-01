//! Opens the window together with OpenGL and brings finished pictures there.

use std::ffi::CStr;
use std::num::NonZeroU32;

use glutin::config::{Config, ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::prelude::*;
use glutin::surface::{Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use raw_window_handle::HasWindowHandle;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

use crate::gl::{self, sharing::Sharing, Gl};

pub struct Context {
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    pub gl: &'static Gl,
    pub sharing: Option<&'static Sharing>,
    canvas: Canvas,
    /// Shows a picture that is on the card already, once one has come.
    #[cfg(not(target_os = "macos"))]
    above: Option<crate::above::Above>,
    #[cfg(target_os = "macos")]
    metal: Option<crate::presentation::Screen>,
}

/// The texture that carries the picture to the window.
#[derive(Default)]
struct Canvas {
    texture: u32,
    framebuffer: u32,
    size: (u32, u32),
}

/// Prefers real graphics cards and needs no smooth edges, the game has its own.
fn choose(configs: Box<dyn Iterator<Item = Config> + '_>) -> Config {
    configs.max_by_key(|c| (c.hardware_accelerated(), u8::MAX - c.num_samples())).expect("no way to draw into a window")
}

impl Context {
    pub fn open(events: &ActiveEventLoop, window: WindowAttributes) -> Result<(Window, Self), String> {
        let text = |e: &dyn std::fmt::Display| e.to_string();
        let template = ConfigTemplateBuilder::new().with_depth_size(0).with_stencil_size(0).with_alpha_size(0);
        let builder = DisplayBuilder::new().with_window_attributes(Some(window));
        let (window, config) = builder.build(events, template, choose).map_err(|e| text(&e))?;
        let window = window.ok_or("no window")?;
        let handle = window.window_handle().map_err(|e| text(&e))?.as_raw();
        let display = config.display();
        let wanted = ContextAttributesBuilder::new()
            .with_profile(GlProfile::Core)
            .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
            .build(Some(handle));
        // SAFETY: the handle belongs to the window above, which lives longer.
        let context = unsafe { display.create_context(&config, &wanted) }.map_err(|e| format!("OpenGL 3.3 is missing: {e}"))?;
        let attributes = window.build_surface_attributes(Default::default()).map_err(|e| text(&e))?;
        // SAFETY: as above.
        let surface = unsafe { display.create_window_surface(&config, &attributes) }.map_err(|e| text(&e))?;
        // AppKit must have only one presenter. Keep the scene's offscreen
        // framebuffers current without ever binding CGL to the Metal view.
        #[cfg(target_os = "macos")]
        let (context, metal) = match context {
            glutin::context::NotCurrentContext::Cgl(cgl) => {
                let current = cgl.make_current_surfaceless().map_err(|e| text(&e))?;
                let context = PossiblyCurrentContext::Cgl(current);
                // SAFETY: winit calls us on the main thread with a live NSView.
                match unsafe { crate::presentation::Screen::open(handle) } {
                    Ok(screen) => (context, Some(screen)),
                    Err(e) => {
                        crate::say!("Metal unavailable, using OpenGL presentation: {e}");
                        context.make_current(&surface).map_err(|e| text(&e))?;
                        (context, None)
                    }
                }
            }
        };
        #[cfg(not(target_os = "macos"))]
        let context = context.make_current(&surface).map_err(|e| text(&e))?;
        if let Err(e) = surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::MIN)) {
            crate::say!("pictures do not wait for the screen: {e}");
        }
        // SAFETY: the context stays current in this thread until the end.
        let gl: &'static Gl = Box::leak(Box::new(unsafe { Gl::load(|name: &CStr| display.get_proc_address(name)) }?));
        // SAFETY: as above.
        let sharing = unsafe { Sharing::find(gl, |name: &CStr| display.get_proc_address(name)) }.map(|s| &*Box::leak(Box::new(s)));
        crate::say!("graphics: {} | {} | {}", gl.text(gl::VENDOR), gl.text(gl::RENDERER), gl.text(gl::VERSION));
        Ok((window, Self { surface, context, gl, sharing, canvas: Canvas::default(),
            #[cfg(not(target_os = "macos"))]
            above: None,
            #[cfg(target_os = "macos")]
            metal,
        }))
    }

    /// The window has to live until this is done.
    pub fn close(self) {
        let Self { surface, context, gl, canvas, .. } = self;
        #[cfg(not(target_os = "macos"))]
        if let Some(above) = &self.above {
            above.release(gl);
        }
        if canvas.texture != 0 {
            gl.delete_framebuffers(1, &canvas.framebuffer);
            gl.delete_textures(1, &canvas.texture);
        }
        match context.make_not_current() {
            Ok(context) => drop(context),
            Err(e) => crate::say!("OpenGL does not let go: {e}"),
        }
        drop(surface);
    }

    pub fn resize(&self, width: u32, height: u32) {
        #[cfg(target_os = "macos")]
        if self.metal.is_some() { return; }
        if let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) {
            self.surface.resize(&self.context, w, h);
        }
    }

    /// Bring pixels to the window by way of a texture.
    fn carry(&mut self, pixels: &[u32], (w, h): (i32, i32), (ww, wh): (i32, i32)) {
        let gl = self.gl;
        if self.canvas.texture == 0 {
            gl.gen_textures(1, &mut self.canvas.texture);
            gl.gen_framebuffers(1, &mut self.canvas.framebuffer);
        }
        gl.bind_texture(gl::TEXTURE_2D, self.canvas.texture);
        gl.bind_framebuffer(gl::READ_FRAMEBUFFER, self.canvas.framebuffer);
        if self.canvas.size != (w as u32, h as u32) {
            self.canvas.size = (w as u32, h as u32);
            gl.tex_image_2d(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, w, h, 0, gl::BGRA, gl::PACKED, std::ptr::null());
            gl.framebuffer_texture_2d(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, self.canvas.texture, 0);
        }
        gl.tex_sub_image_2d(gl::TEXTURE_2D, 0, 0, 0, w, h, gl::BGRA, gl::PACKED, pixels.as_ptr().cast());
        gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, 0);
        // The window has its first row at the bottom.
        gl.blit_framebuffer(0, 0, w, h, 0, wh, ww, 0, gl::COLOR_BUFFER_BIT, gl::LINEAR);
    }

    /// Show ARGB pixels over the whole window. Leaves the state of OpenGL as
    /// it was. `shot` gets what is in the window.
    ///
    /// With a texture as `scene` the picture is in that one, and the pixels lie
    /// over it, weakened by their alpha.
    pub fn show(&mut self, scene: u32, pixels: &[u32], size: (u32, u32), window: (u32, u32), shot: Option<&mut Vec<u32>>) {
        let gl = self.gl;
        let (w, h) = (size.0 as i32, size.1 as i32);
        let (ww, wh) = (window.0 as i32, window.1 as i32);
        if pixels.is_empty() || pixels.len() != (size.0 * size.1) as usize || ww == 0 || wh == 0 {
            return;
        }
        #[cfg(target_os = "macos")]
        if let Some(metal) = &mut self.metal {
            if let Err(e) = metal.show(pixels, size, window, shot) {
                crate::say!("Metal could not present the picture: {e}");
            }
            return;
        }
        let old = [gl::TEXTURE_BINDING_2D, gl::READ_FRAMEBUFFER_BINDING, gl::DRAW_FRAMEBUFFER_BINDING].map(|k| gl.number(k) as u32);
        #[cfg(not(target_os = "macos"))]
        let over = scene != 0 && {
            if self.above.is_none() {
                self.above = crate::above::Above::new(gl);
            }
            self.above.as_mut().map(|above| above.draw(gl, scene, pixels, size, (ww, wh))).is_some()
        };
        #[cfg(target_os = "macos")]
        let over = false && scene != 0;
        if !over {
            self.carry(pixels, (w, h), (ww, wh));
        }
        if let Some(shot) = shot {
            shot.resize((ww * wh) as usize, 0);
            gl.bind_framebuffer(gl::READ_FRAMEBUFFER, 0);
            gl.read_pixels(0, 0, ww, wh, gl::BGRA, gl::PACKED, shot.as_mut_ptr().cast());
            let rows: Vec<u32> = shot.chunks_exact(ww as usize).rev().flatten().copied().collect();
            *shot = rows;
        }
        gl.bind_texture(gl::TEXTURE_2D, old[0]);
        gl.bind_framebuffer(gl::READ_FRAMEBUFFER, old[1]);
        gl.bind_framebuffer(gl::DRAW_FRAMEBUFFER, old[2]);
        if let Err(e) = self.surface.swap_buffers(&self.context) {
            crate::say!("the picture did not reach the window: {e}");
        }
    }
}
