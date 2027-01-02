//! Android installs programs itself and asks the player before.

use std::sync::atomic::Ordering::Relaxed;

use forger_platform::android::java;

pub const PACKAGE: &str = "forger.apk";

pub fn hand_over(game: impl FnOnce() -> bool) -> bool {
    game()
}

/// Opens the question of Android. What comes of it is told later.
pub fn install() -> bool {
    java::FAILED.store(false, Relaxed);
    let file = super::fetch::folder().map(|f| f.join(PACKAGE)).filter(|f| f.is_file());
    file.and_then(|f| Some(java::install(f.to_str()?))).unwrap_or(false)
}

pub fn restart() -> bool {
    false
}

/// Once after it went wrong. Whoever only says no is asked again later.
pub fn refused() -> bool {
    java::FAILED.swap(false, Relaxed)
}
