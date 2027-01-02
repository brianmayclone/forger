//! Stands in for libgl of anyOS. The game speaks OpenGL ES 2.0 with a few
//! extensions, this passes it on to OpenGL 3.3 of the graphics card.
//!
//! Two things differ. Pictures of anyOS begin with their top row, so every
//! vertex shader gets a line that turns the picture over, see `shader`. And
//! framebuffer 0 is a texture here, see `target`: the game draws its menus
//! and displays over the finished picture before it goes to the window.

#[cfg(test)]
extern crate alloc;

mod astc;
mod blocks;
mod constants;
mod draw;
mod math;
#[cfg(not(any(target_os = "android", target_family = "wasm")))]
mod rays;
#[cfg(any(target_os = "android", target_family = "wasm"))]
#[path = "rays/none.rs"]
mod rays;
mod samples;
mod shader;
mod shadow;
mod smaa;
mod state;
mod target;
mod texture;

pub use constants::*;
pub use draw::*;
pub use math::*;
pub use rays::*;
pub use samples::*;
pub use shader::*;
pub use shadow::*;
pub use smaa::*;
pub use state::*;
pub use target::*;
pub use texture::*;

use forger_platform::gl::Gl;

/// The functions of the driver. They work in the thread of the window.
pub(crate) fn gl() -> &'static Gl {
    thread_local! {
        static GL: Gl0 = Gl0(forger_platform::window::gl().expect("OpenGL is used before there is a window"));
    }
    GL.with(|gl| gl.0)
}

struct Gl0(&'static Gl);

/// Needs the window. True if it has OpenGL.
pub fn init() -> bool {
    forger_platform::window::gl().is_some()
}
