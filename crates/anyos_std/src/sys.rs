use std::sync::OnceLock;
use std::time::Instant;

/// Milliseconds, counted from the first question on.
pub fn uptime_ms() -> u32 {
    static BEGIN: OnceLock<Instant> = OnceLock::new();
    // Zero means "never" in some places of the game.
    BEGIN.get_or_init(Instant::now).elapsed().as_millis() as u32 + 1000
}
