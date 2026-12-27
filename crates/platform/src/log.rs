//! What the game reports goes to the terminal and to a file, because games
//! on Windows and macOS usually have no terminal.

use std::fs::File;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

fn file() -> Option<&'static Mutex<File>> {
    // A browser has a console for that.
    if cfg!(target_family = "wasm") {
        return None;
    }
    static LOG: OnceLock<Option<Mutex<File>>> = OnceLock::new();
    LOG.get_or_init(|| {
        let folder = crate::paths::own()?;
        std::fs::create_dir_all(&folder).ok()?;
        // A game beside a server on the same computer keeps its own, and an
        // order to the server is none of both.
        let begun_as = |what: &str| std::env::args_os().any(|a| a.to_string_lossy().starts_with(what));
        if begun_as("--tell=") {
            return None;
        }
        let name = if begun_as("--server") { "server.log" } else { "forger.log" };
        Some(Mutex::new(File::create(folder.join(name)).ok()?))
    })
    .as_ref()
}

pub fn write(text: std::fmt::Arguments) {
    let _ = std::io::stdout().lock().write_fmt(text);
    if let Some(file) = file() {
        if let Ok(mut file) = file.lock() {
            let _ = file.write_fmt(text);
        }
    }
}

#[macro_export]
macro_rules! say {
    ($($arg:tt)*) => ($crate::log::write(format_args!("forger: {}\n", format_args!($($arg)*))));
}

/// Keeps the reason of a crash.
pub fn catch_panics() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write(format_args!("forger: stopped: {info}\n"));
        usual(info);
    }));
}
