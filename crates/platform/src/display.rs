//! Display sizes are physical pixels. A missing selection always means the
//! current screen at its desktop resolution, without changing its mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Window,
    Borderless,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mode {
    pub size: [u32; 2],
    pub hertz: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub key: String,
    pub name: String,
    pub size: [u32; 2],
    pub modes: Vec<Mode>,
}

#[cfg(all(feature = "screen", not(any(target_os = "android", target_family = "wasm"))))]
pub use crate::window::magnify as set_magnify;
#[cfg(all(feature = "screen", not(any(target_os = "android", target_family = "wasm"))))]
pub use crate::window::display::{changes_modes, points, refresh_millihertz, screens, shape, wear};

#[cfg(any(not(feature = "screen"), target_os = "android", target_family = "wasm"))]
pub use simple::*;

#[cfg(any(not(feature = "screen"), target_os = "android", target_family = "wasm"))]
mod simple {
    use super::{Mode, Screen, Shape};
    use crate::window;

    pub fn points() -> [u32; 2] {
        #[cfg(target_family = "wasm")]
        {
            window::web_points()
        }
        #[cfg(target_os = "android")]
        {
            window::points()
        }
        #[cfg(not(any(target_os = "android", target_family = "wasm")))]
        {
            window::size().into()
        }
    }
    pub fn screens() -> Vec<Screen> {
        Vec::new()
    }
    pub fn refresh_millihertz() -> u32 {
        #[cfg(target_os = "android")]
        return window::refresh_millihertz();
        #[cfg(not(target_os = "android"))]
        0
    }
    /// The page or the phone decides how large menus are.
    pub fn set_magnify(_: u32) {}
    pub fn changes_modes() -> bool {
        false
    }

    pub fn shape() -> Shape {
        #[cfg(target_family = "wasm")]
        if window::web_is_fullscreen() {
            return Shape::Full;
        }
        Shape::Window
    }

    pub fn wear(want: Shape, _: Option<&str>, _: Option<Mode>) -> Result<Shape, String> {
        #[cfg(target_family = "wasm")]
        {
            window::web_fullscreen(want != Shape::Window);
            // The browser confirms or refuses later through Fullscreen.
            Ok(if want == Shape::Window { Shape::Window } else { Shape::Full })
        }
        #[cfg(not(target_family = "wasm"))]
        {
            let _ = want;
            Err("no window".into())
        }
    }
}
