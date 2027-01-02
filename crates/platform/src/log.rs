//! What the game reports goes to the terminal and to a file, because games
//! on Windows and macOS usually have no terminal.

use std::fs::File;
use std::io::Write;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

fn file() -> Option<&'static Mutex<File>> {
    // A browser has a console for that, and tests are not about the user.
    if cfg!(any(target_family = "wasm", test)) {
        return None;
    }
    static LOG: OnceLock<Option<Mutex<File>>> = OnceLock::new();
    LOG.get_or_init(|| {
        let folder = crate::paths::own()?;
        std::fs::create_dir_all(&folder).ok()?;
        // A game beside a server on the same computer keeps its own, and an
        // order to the server is none of both.
        let begun_as = |what: &str| crate::role::arguments().iter().any(|a| a.starts_with(what));
        if begun_as("--tell=") {
            return None;
        }
        let name = if begun_as("--server") { "server.log" } else { "forger.log" };
        Some(Mutex::new(File::create(folder.join(name)).ok()?))
    })
    .as_ref()
}

/// Lines that are not written yet. A busy disk keeps a line waiting for a
/// second or more, and neither the game nor a server may stand still for that.
#[derive(Default)]
struct Waiting {
    text: String,
    /// The writer has taken lines and is not done with them.
    writing: bool,
    /// Whether there is a writer: not yet, yes, or it could not start.
    writer: Option<bool>,
    lost: usize,
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting { text: String::new(), writing: false, writer: None, lost: 0 });
static NEWS: Condvar = Condvar::new();
/// More than this is only kept if the disk stands still for long.
const ROOM: usize = 1 << 20;

fn waiting() -> MutexGuard<'static, Waiting> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn put(text: &str) {
    #[cfg(target_os = "android")]
    for line in text.lines() {
        #[link(name = "log")]
        extern "C" {
            fn __android_log_write(level: i32, tag: *const std::ffi::c_char, text: *const std::ffi::c_char) -> i32;
        }
        if let Ok(line) = std::ffi::CString::new(line) {
            // SAFETY: two texts that end with a zero.
            unsafe { __android_log_write(4, c"forger".as_ptr(), line.as_ptr()) };
        }
    }
    let _ = std::io::stdout().lock().write_all(text.as_bytes());
    if let Some(file) = file() {
        let _ = file.lock().unwrap_or_else(PoisonError::into_inner).write_all(text.as_bytes());
    }
}

fn work() {
    let mut all = waiting();
    loop {
        while all.text.is_empty() {
            all = NEWS.wait(all).unwrap_or_else(PoisonError::into_inner);
        }
        let mut text = std::mem::take(&mut all.text);
        let lost = std::mem::take(&mut all.lost);
        all.writing = true;
        drop(all);
        if lost > 0 {
            text.push_str(&format!("forger: {lost} reports are missing here, the disk was too slow\n"));
        }
        put(&text);
        all = waiting();
        all.writing = false;
        NEWS.notify_all();
    }
}

pub fn write(text: std::fmt::Arguments) {
    if cfg!(target_family = "wasm") {
        return put(&text.to_string());
    }
    let text = text.to_string();
    let mut all = waiting();
    let writer = all.writer.unwrap_or_else(|| std::thread::Builder::new().name("log".into()).spawn(work).is_ok());
    all.writer = Some(writer);
    if !writer {
        drop(all);
        return put(&text);
    }
    if all.text.len() + text.len() > ROOM {
        all.lost += 1;
    } else {
        all.text.push_str(&text);
    }
    NEWS.notify_all();
}

/// Waits until everything is written, before the program ends. A disk that
/// does not answer is not waited for longer than this.
pub fn flush() {
    let end = Instant::now() + Duration::from_secs(5);
    let mut all = waiting();
    while all.writer == Some(true) && (all.writing || !all.text.is_empty()) {
        let Some(left) = end.checked_duration_since(Instant::now()) else { return };
        all = NEWS.wait_timeout(all, left).unwrap_or_else(PoisonError::into_inner).0;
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
        flush();
        usual(info);
    }));
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    #[test]
    fn nothing_is_left_after_a_flush() {
        for i in 0..1000 {
            crate::say!("line {i}");
        }
        super::flush();
        let all = super::waiting();
        assert!(all.text.is_empty() && !all.writing && all.lost == 0);
    }
}
