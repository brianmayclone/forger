use forger_platform::clipboard;

pub fn clipboard_set(text: &str) {
    clipboard::set(text);
}

/// Gives how many bytes were written. Never cuts a letter in two.
pub fn clipboard_get(buf: &mut [u8]) -> u32 {
    let text = clipboard::get();
    let len = text.floor_char_boundary(buf.len());
    buf[..len].copy_from_slice(&text.as_bytes()[..len]);
    len as u32
}
