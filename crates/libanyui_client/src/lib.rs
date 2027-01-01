//! Stands in for libanyui of anyOS. Forger uses one window that a canvas
//! fills, so there is exactly that.

mod canvas;
mod clipboard;
pub mod display;
mod events;
mod fonts;
mod window;

pub use canvas::Canvas;
pub use clipboard::{clipboard_get, clipboard_set};
pub use events::{quit, run, run_once, set_timer, KeyEvent};
pub use fonts::measure_text;
pub use window::{EventArgs, Window};

pub const DOCK_FILL: u32 = 5;

pub const KEY_ENTER: u32 = 0x100;
pub const KEY_BACKSPACE: u32 = 0x101;
pub const KEY_TAB: u32 = 0x102;
pub const KEY_ESCAPE: u32 = 0x103;
pub const KEY_SPACE: u32 = 0x104;
pub const KEY_UP: u32 = 0x105;
pub const KEY_DOWN: u32 = 0x106;
pub const KEY_LEFT: u32 = 0x107;
pub const KEY_RIGHT: u32 = 0x108;
pub const KEY_DELETE: u32 = 0x120;
pub const KEY_HOME: u32 = 0x121;
pub const KEY_END: u32 = 0x122;

/// The window opens later, with its title and size.
pub fn init() -> bool {
    true
}
