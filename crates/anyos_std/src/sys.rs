use std::sync::OnceLock;
use std::time::Instant;

/// Milliseconds, counted from the first question on.
pub fn uptime_ms() -> u32 {
    static BEGIN: OnceLock<Instant> = OnceLock::new();
    // Zero means "never" in some places of the game.
    BEGIN.get_or_init(Instant::now).elapsed().as_millis() as u32 + 1000
}

/// Random numbers nobody can guess, or false.
pub fn random_strong(buf: &mut [u8]) -> bool {
    forger_platform::secret::random(buf)
}

/// There is no serial console the system talks to.
pub fn serial_verbose() -> bool {
    false
}

pub fn set_serial_verbose(_on: bool) -> u32 {
    0
}
