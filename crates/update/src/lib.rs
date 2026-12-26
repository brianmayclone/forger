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


#[cfg(not(target_family = "wasm"))]
mod fetch;
#[cfg(not(target_family = "wasm"))]
mod launch;
#[cfg(not(target_family = "wasm"))]
mod sign;
#[cfg(not(target_family = "wasm"))]
mod tag;
#[cfg(target_family = "wasm")]
mod web;

#[cfg(not(target_family = "wasm"))]
pub use here::*;
#[cfg(not(target_family = "wasm"))]
pub(crate) use here::OWN;
#[cfg(target_family = "wasm")]
pub use web::*;

#[cfg(not(target_family = "wasm"))]
mod here;
