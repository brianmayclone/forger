//! Forger as an app for Android: a thin activity in Java brings the surface and
//! what happens, everything else is here.

#[cfg(target_os = "android")]
pub mod context;
#[cfg(target_os = "android")]
pub mod java;
pub mod pace;
pub mod pack;
#[cfg(target_os = "android")]
pub mod window;
