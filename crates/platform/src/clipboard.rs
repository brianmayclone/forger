//! Text to other programs and from them.

#[cfg(target_os = "android")]
mod system {
    pub use crate::android::java::{copy as set, paste as get};
}

#[cfg(all(feature = "screen", not(any(target_os = "android", target_family = "wasm"))))]
mod system {
    use std::cell::RefCell;

    use arboard::Clipboard;

    thread_local! {
        // On Linux the text is gone as soon as nobody holds this any more.
        static BOARD: RefCell<Option<Clipboard>> = const { RefCell::new(None) };
    }

    fn with<T>(work: impl FnOnce(&mut Clipboard) -> Result<T, arboard::Error>) -> Option<T> {
        BOARD.with(|board| {
            let mut board = board.borrow_mut();
            if board.is_none() {
                *board = Clipboard::new().map_err(|why| crate::say!("no clipboard: {why}")).ok();
            }
            work(board.as_mut()?).ok()
        })
    }

    pub fn set(text: &str) {
        if with(|b| b.set_text(text)).is_none() {
            crate::say!("the text could not be copied");
        }
    }

    pub fn get() -> String {
        with(|b| b.get_text()).unwrap_or_default()
    }
}

#[cfg(not(any(target_os = "android", all(feature = "screen", not(target_family = "wasm")))))]
mod system {
    pub fn set(_: &str) {}

    pub fn get() -> String {
        String::new()
    }
}

pub use system::*;
