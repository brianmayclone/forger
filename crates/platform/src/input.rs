//! What a person does, the same on every system.

/// What is held together with a key, numbered as in libanyui.
pub const MOD_SHIFT: u32 = 1;
pub const MOD_CTRL: u32 = 2;
pub const MOD_ALT: u32 = 4;
pub const MOD_ALTGR: u32 = 16;

/// Keys as libanyui numbers them. Others have the number of their letter.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Key { down: bool, key: u32, ch: u32, modifiers: u32 },
    /// 1 is left, 2 right and 3 the wheel.
    Button { down: bool, button: u32 },
    /// Way of the mouse while the game holds it.
    Motion(i32, i32),
    Wheel(i32),
    Blur,
    Fullscreen(bool),
    Close,
}

/// Number and letter of keys that have a name.
pub fn key_named(name: &str) -> Option<(u32, u32)> {
    Some(match name {
        "Enter" => (0x100, 0),
        "Backspace" => (0x101, 0),
        "Tab" => (0x102, 0),
        "Escape" => (0x103, 0),
        "Space" => (0x104, ' ' as u32),
        "ArrowUp" => (0x105, 0),
        "ArrowDown" => (0x106, 0),
        "ArrowLeft" => (0x107, 0),
        "ArrowRight" => (0x108, 0),
        "Delete" => (0x120, 0),
        "Home" => (0x121, 0),
        "End" => (0x122, 0),
        "PageUp" => (0x123, 0),
        "PageDown" => (0x124, 0),
        _ => {
            let n: u32 = name.strip_prefix('F')?.parse().ok()?;
            ((1..=12).contains(&n).then_some(0x13F + n)?, 0)
        }
    })
}
