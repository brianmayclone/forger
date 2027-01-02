//! Whether this program is the game or the server, and what it was asked for.

use std::sync::atomic::{AtomicBool, Ordering};

static SERVER: AtomicBool = AtomicBool::new(false);

/// This is the program for servers. Called first.
pub fn serve() {
    SERVER.store(true, Ordering::Relaxed);
}

/// Whether this is the program for servers. The game can be one, too, but it
/// stays the program of the game.
pub fn is_server() -> bool {
    SERVER.load(Ordering::Relaxed)
}

/// Whether this is about the service of Windows: to be it, or with `--tell` to
/// give it orders.
pub fn is_service() -> bool {
    cfg!(windows) && is_server() && std::env::args_os().any(|a| a == "--service")
}

/// Everything after the name of the program. The server needs no `--server`,
/// it can do nothing else but give orders to one that runs.
pub fn arguments() -> Vec<String> {
    // Nobody types an order to start an app, only tests have some.
    if cfg!(target_os = "android") {
        return std::env::var("FORGER_ARGS").unwrap_or_default().split_whitespace().map(String::from).collect();
    }
    let mut all: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let told = |what: &str| all.iter().any(|a| a.starts_with(what));
    if is_server() && !told("--server") && !told("--tell=") {
        all.insert(0, "--server".into());
    }
    all
}
