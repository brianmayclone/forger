//! Everything Forger needs from Windows, Linux, macOS, Android or a browser. The crates
//! that stand in for the libraries of anyOS build on this one and hold no code
//! for a single system themselves.

#[cfg(all(feature = "screen", not(target_family = "wasm")))]
pub mod audio;
#[cfg(all(feature = "screen", not(any(target_os = "android", target_family = "wasm"))))]
#[cfg_attr(all(target_os = "macos", feature = "angle"), path = "angle.rs")]
pub mod context;
#[cfg(any(all(feature = "screen", target_os = "macos", feature = "angle"), all(test, target_os = "linux")))]
mod egl;
#[cfg(all(feature = "screen", target_os = "macos"))]
mod presentation;
#[cfg(all(feature = "screen", not(target_os = "macos"), not(target_family = "wasm")))]
mod above;
#[cfg(any(feature = "screen", target_family = "wasm"))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
mod bands;
pub mod clipboard;
pub mod display;
pub mod files;
pub mod clock;
pub mod gl;
pub mod input;
pub mod log;
pub mod net;
pub mod paths;
pub mod picture;
pub mod role;
pub mod script;
pub mod secret;
#[cfg(windows)]
pub mod service;
pub mod stop;
#[cfg(all(feature = "screen", not(any(target_os = "android", target_family = "wasm"))))]
pub mod window;
#[cfg(any(target_os = "android", all(test, unix)))]
pub mod android;
#[cfg(target_os = "android")]
pub use android::window;

#[cfg(target_family = "wasm")]
#[path = "web/audio.rs"]
pub mod audio;
#[cfg(target_family = "wasm")]
#[path = "web/window.rs"]
pub mod window;

#[cfg(not(any(feature = "screen", target_family = "wasm")))]
#[path = "bare/audio.rs"]
pub mod audio;
#[cfg(not(any(feature = "screen", target_family = "wasm")))]
#[path = "bare/window.rs"]
pub mod window;
