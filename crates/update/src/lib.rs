//! Keeps the game up to date without asking.
//!
//! The installed game never changes. A newer one is loaded in the background
//! to `.forger/program`, and from the next start on the installed one hands
//! over to it, see `launch`. So nobody needs an administrator, nothing is
//! replaced while it runs, and if the new one does not start, the installed
//! one goes on.
//!
//! Only files with the signature of `packaging/update-key.txt` are taken, and
//! only newer ones. Nothing about the user or the computer is sent.

#[cfg_attr(target_family = "wasm", path = "web.rs")]
mod here;

pub use here::*;
