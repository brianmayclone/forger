//! Stands in for the standard library of anyOS with what Forger uses of it.
//! Whatever needs no system comes from anyOS itself.

extern crate alloc;

#[path = "../../../anyos/libs/stdlib/src/catalog.rs"]
#[allow(clippy::all, dead_code)]
pub mod catalog;
#[path = "../../../anyos/libs/stdlib/src/collections/mod.rs"]
#[allow(clippy::all)]
pub mod collections;
#[path = "../../../anyos/libs/stdlib/src/hashmap.rs"]
pub mod hashmap;
// Let Rust resolve i18n's children relative to its own module directory.
#[path = "../../../anyos/libs/stdlib/src"]
mod shared {
    #[allow(clippy::all, static_mut_refs)]
    pub mod i18n;
}
pub use shared::i18n;
#[path = "../../../anyos/libs/stdlib/src/json.rs"]
#[allow(clippy::all)]
pub mod json;
#[path = "../../../anyos/libs/stdlib/src/names.rs"]
#[allow(clippy::all)]
pub mod names;
#[path = "../../../anyos/libs/stdlib/src/quantity.rs"]
#[allow(clippy::all)]
pub mod quantity;

pub mod audio;
pub mod env;
pub mod fs;
pub mod ipc;
pub mod net;
pub mod process;
pub mod sys;
pub mod timezone;

/// Newer versions of the game. No part of anyOS, where the store does it.
pub use forger_update as update;

pub use alloc::{boxed::Box, format, string::String, vec, vec::Vec};

#[doc(hidden)]
pub use forger_platform::log::write as write_log;

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => ($crate::write_log(format_args!($($arg)*)));
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\n"));
    ($($arg:tt)*) => ($crate::print!("{}\n", format_args!($($arg)*)));
}

/// Runs the game and gives the result for the system. `package` is the one of
/// the program, the game or the server.
#[doc(hidden)]
pub fn start(package: &str, main: fn()) -> i32 {
    let result = run(package, main);
    forger_platform::log::flush();
    result
}

fn run(package: &str, main: fn()) -> i32 {
    if package == "forger_server" {
        forger_platform::role::serve();
    }
    forger_platform::log::catch_panics();
    #[cfg(windows)]
    if forger_platform::role::is_service() && !std::env::args().any(|a| a.starts_with("--tell=")) {
        static MAIN: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();
        let _ = MAIN.set(main);
        let work = || MAIN.get().is_some_and(|main| std::panic::catch_unwind(main).is_ok());
        if !forger_platform::service::run(work) {
            forger_platform::say!("--service is for Windows itself, see install-service.cmd");
            return 1;
        }
        return 0;
    }
    let good = forger_update::hand_over(|| std::panic::catch_unwind(main).is_ok());
    if good { 0 } else { 1 }
}

/// The game has no `main` of Rust, so this is the one of C.
#[macro_export]
macro_rules! entry {
    ($main:path) => {
        extern crate alloc;

        /// The name that the start code of WASI looks for.
        #[cfg(target_family = "wasm")]
        #[export_name = "__main_void"]
        pub extern "C" fn __start() -> i32 {
            $crate::start(env!("CARGO_PKG_NAME"), $main)
        }

        /// What starts Android apps has a `main` of its own.
        #[cfg(target_os = "android")]
        #[export_name = "forger_main"]
        pub extern "C" fn __start(_count: i32, _args: *const *const u8) -> i32 {
            $crate::start(env!("CARGO_PKG_NAME"), $main)
        }

        #[cfg(not(any(target_os = "android", target_family = "wasm")))]
        #[export_name = "main"]
        pub extern "C" fn __start(_count: i32, _args: *const *const u8) -> i32 {
            $crate::start(env!("CARGO_PKG_NAME"), $main)
        }
    };
}
