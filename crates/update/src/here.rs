//! Programs that are installed, see the crate.

mod fetch;
mod launch;
mod sign;
mod tag;

use std::sync::atomic::{AtomicBool, Ordering::*};

pub use launch::{hand_over, restart};

/// The release this program belongs to. Programs that somebody built at home
/// have none and stay as they are.
const OWN: Option<&str> = option_env!("FORGER_TAG");

static READY: AtomicBool = AtomicBool::new(false);

/// Whether this program can become a newer one.
pub fn possible() -> bool {
    // What is loaded is the game, which is no replacement for the server.
    !forger_platform::role::is_server() && OWN.and_then(tag::Tag::read).is_some() && sign::key().is_some()
}

/// Look for a newer version, once. It takes a thread of its own.
pub fn look() {
    static LOOKS: AtomicBool = AtomicBool::new(false);
    if !possible() || LOOKS.swap(true, AcqRel) {
        return;
    }
    let work = || match fetch::newer() {
        Ok(Some(tag)) => {
            forger_platform::say!("version {tag} is ready for the next start");
            READY.store(true, Release);
        }
        Ok(None) => forger_platform::say!("this is the newest version"),
        Err(why) => forger_platform::say!("no look for a newer version: {why}"),
    };
    let _ = std::thread::Builder::new().name("update".into()).spawn(work);
}

/// A newer version waits for the next start.
pub fn ready() -> bool {
    READY.load(Acquire)
}
