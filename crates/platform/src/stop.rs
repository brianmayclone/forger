//! The wish of the system or of the user that a program without a window ends:
//! Ctrl+C, the end of a service, or the computer shuts down.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;

static WISHED: AtomicBool = AtomicBool::new(false);

/// Whether the program shall save and end. The first question starts to
/// listen; before it the system ends the program as usual.
pub fn wished() -> bool {
    static LISTEN: Once = Once::new();
    LISTEN.call_once(listen);
    WISHED.load(Ordering::Relaxed)
}

/// The same wish from elsewhere, see `service`.
#[cfg(windows)]
pub fn wish() {
    WISHED.store(true, Ordering::Relaxed);
}

/// The second time the signal ends the program at once.
#[cfg(unix)]
fn listen() {
    extern "C" fn heard(_: libc::c_int) {
        WISHED.store(true, Ordering::Relaxed);
    }
    for signal in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
        // SAFETY: all fields may be zero, and the function only sets a flag.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = heard as extern "C" fn(libc::c_int) as usize;
            action.sa_flags = libc::SA_RESTART | libc::SA_RESETHAND;
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
}

#[cfg(windows)]
fn listen() {
    use windows_sys::Win32::System::Console::{SetConsoleCtrlHandler, CTRL_BREAK_EVENT, CTRL_C_EVENT};
    unsafe extern "system" fn heard(event: u32) -> i32 {
        if WISHED.swap(true, Ordering::Relaxed) {
            return 0;
        }
        if event != CTRL_C_EVENT && event != CTRL_BREAK_EVENT {
            // Windows ends the program as soon as this returns. It has its own
            // limit of a few seconds for it.
            std::thread::sleep(std::time::Duration::from_secs(20));
        }
        1
    }
    // SAFETY: the function stays, and it only sets a flag and waits.
    unsafe { SetConsoleCtrlHandler(Some(heard), 1) };
}

#[cfg(not(any(unix, windows)))]
fn listen() {}

#[cfg(all(test, unix))]
mod tests {
    #[test]
    fn a_signal_is_a_wish() {
        assert!(!super::wished());
        // SAFETY: the signal is caught since the line above.
        unsafe { libc::raise(libc::SIGTERM) };
        assert!(super::wished());
    }
}
