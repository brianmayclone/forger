//! No window, for servers.

use std::time::Duration;

use crate::gl::Gl;
pub use crate::input::{key_named, Event};

pub fn open(_title: &str, _width: u32, _height: u32) -> Result<(), String> {
    Err("this program has no window, it is the server".into())
}

pub fn pump(wait: Duration) {
    std::thread::sleep(wait);
}

pub fn next_event() -> Option<Event> {
    None
}

pub fn gl() -> Option<&'static Gl> {
    None
}

pub fn sharing() -> Option<&'static crate::gl::sharing::Sharing> {
    None
}

pub fn before_the_end(_work: fn()) {}

pub fn shut() {}

pub fn close() {}

pub fn size() -> (u32, u32) {
    (0, 0)
}

pub fn mouse() -> (i32, i32, u32) {
    (0, 0, 0)
}

pub fn capture(_on: bool) {}

pub fn show(_pixels: &[u32], _size: (u32, u32)) {}

pub fn stays() -> bool {
    true
}

pub fn scene(_texture: u32, _width: u32, _height: u32) {}
