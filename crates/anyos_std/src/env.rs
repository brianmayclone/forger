/// Writes the value to `buf` and gives its length, `u32::MAX` without one.
pub fn get(key: &str, buf: &mut [u8]) -> u32 {
    let value = match key {
        "HOME" => forger_platform::paths::home(),
        "LANG" => Some(forger_platform::paths::language()),
        "USER" => std::env::var("USER").or_else(|_| std::env::var("USERNAME")).ok(),
        _ => std::env::var(key).ok(),
    };
    let Some(value) = value.filter(|v| v.len() <= buf.len()) else { return u32::MAX };
    buf[..value.len()].copy_from_slice(value.as_bytes());
    value.len() as u32
}

/// For this program only.
pub fn set(key: &str, value: &str) {
    std::env::set_var(if key == "LANG" { "FORGER_LANG" } else { key }, value);
}
