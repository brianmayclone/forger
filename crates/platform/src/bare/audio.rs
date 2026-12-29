//! No sound, for servers.

type Frame = [i16; 2];

pub fn available() -> bool {
    false
}

pub fn pending() -> usize {
    0
}

pub fn write(_frames: impl Iterator<Item = Frame>) -> usize {
    0
}

pub fn ahead() -> usize {
    0
}
