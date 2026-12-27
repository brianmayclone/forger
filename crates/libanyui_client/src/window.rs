use crate::canvas::Canvas;
use crate::events::{on, KeyEvent, Slot};

pub struct EventArgs {
    pub id: u32,
}

#[derive(Clone, Copy)]
pub struct Window(());

impl Window {
    /// The place on the screen is up to the system.
    pub fn new(title: &str, _x: i32, _y: i32, width: u32, height: u32) -> Self {
        if let Err(why) = forger_platform::window::open(title, width, height) {
            forger_platform::say!("no window: {why}");
            forger_platform::log::flush();
            std::process::exit(1);
        }
        crate::canvas::fit();
        Self(())
    }

    pub fn add(&self, _canvas: &Canvas) {}

    pub fn set_visible(&self, _visible: bool) {}

    /// Without its pointer the game gets the way of the mouse instead.
    pub fn set_cursor_visible(&self, visible: bool) {
        forger_platform::window::capture(!visible);
    }

    /// F11 and Alt+Enter always work.
    pub fn set_fullscreen_capable(&self, _enter: bool) {}

    pub fn on_blur(&self, mut f: impl FnMut(&EventArgs) + 'static) {
        on(Slot::Blur, move |_| f(&EventArgs { id: 1 }));
    }

    pub fn on_close(&self, mut f: impl FnMut(&EventArgs) + 'static) {
        on(Slot::Close, move |_| f(&EventArgs { id: 1 }));
    }

    pub fn on_fullscreen_enter(&self, mut f: impl FnMut(&EventArgs) + 'static) {
        on(Slot::FullscreenEnter, move |_| f(&EventArgs { id: 1 }));
    }

    pub fn on_fullscreen_exit(&self, mut f: impl FnMut(&EventArgs) + 'static) {
        on(Slot::FullscreenExit, move |_| f(&EventArgs { id: 1 }));
    }

    pub fn on_key_down(&self, mut f: impl FnMut(&KeyEvent) + 'static) {
        on(Slot::KeyDown, move |[keycode, char_code, modifiers]| f(&KeyEvent { keycode, char_code, modifiers }));
    }

    pub fn on_key_up(&self, mut f: impl FnMut(&KeyEvent) + 'static) {
        on(Slot::KeyUp, move |[keycode, char_code, modifiers]| f(&KeyEvent { keycode, char_code, modifiers }));
    }
}
