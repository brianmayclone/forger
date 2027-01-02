//! Hands what happens to the functions the game has registered. None of them
//! runs while another one does.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use forger_platform::input;
use forger_platform::window::{self, Event};

pub struct KeyEvent {
    pub keycode: u32,
    pub char_code: u32,
    pub modifiers: u32,
}

impl KeyEvent {
    /// Control, or Command on a Mac.
    pub fn ctrl(&self) -> bool {
        self.modifiers & input::MOD_CTRL != 0
    }

    /// AltGr selects the third character of a key and is not Alt.
    pub fn altgr(&self) -> bool {
        self.modifiers & input::MOD_ALTGR != 0
    }
}

#[derive(Clone, Copy)]
pub enum Slot {
    KeyDown,
    KeyUp,
    MouseDown,
    MouseUp,
    Motion,
    Wheel,
    Blur,
    Close,
    FullscreenEnter,
    FullscreenExit,
}

type Callback = Box<dyn FnMut([u32; 3])>;
const NONE: Option<Callback> = None;

struct Timer {
    every: Duration,
    due: Instant,
    work: Box<dyn FnMut()>,
}

thread_local! {
    static SLOTS: RefCell<[Option<Callback>; 10]> = const { RefCell::new([NONE; 10]) };
    static INTERVAL: Cell<Option<Duration>> = const { Cell::new(None) };
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

pub fn on(slot: Slot, f: impl FnMut([u32; 3]) + 'static) {
    SLOTS.with(|s| s.borrow_mut()[slot as usize] = Some(Box::new(f)));
}

fn call(slot: Slot, args: [u32; 3]) {
    let taken = SLOTS.with(|s| s.borrow_mut()[slot as usize].take());
    if let Some(mut f) = taken {
        f(args);
        SLOTS.with(|s| {
            s.borrow_mut()[slot as usize].get_or_insert(f);
        });
    }
}

fn interval(hertz: Option<u32>) -> Duration {
    match hertz {
        Some(n @ (30 | 60 | 120)) => Duration::from_secs_f64(1.0 / n as f64),
        // Zero follows the display, including changes while moving the window.
        _ => Duration::ZERO,
    }
}

pub(crate) fn limit(hertz: Option<u32>) {
    let hertz = if cfg!(target_os = "android") { Some(0) } else { hertz };
    INTERVAL.set(Some(interval(hertz)));
}

/// One timer is enough for the game.
pub fn set_timer(ms: u32, work: impl FnMut() + 'static) -> u32 {
    let timer = Timer { every: Duration::from_millis(ms as u64), due: Instant::now(), work: Box::new(work) };
    TIMER.with(|t| *t.borrow_mut() = Some(timer));
    1
}

/// False once the window is closed.
fn hand_out() -> bool {
    crate::canvas::fit();
    while let Some(event) = window::next_event() {
        match event {
            Event::Key { down, key, ch, modifiers } => call(if down { Slot::KeyDown } else { Slot::KeyUp }, [key, ch, modifiers]),
            Event::Button { down, button } => {
                let (x, y, _) = window::mouse();
                call(if down { Slot::MouseDown } else { Slot::MouseUp }, [x as u32, y as u32, button]);
            }
            Event::Motion(x, y) => call(Slot::Motion, [x as u32, y as u32, 0]),
            Event::Wheel(by) => call(Slot::Wheel, [by as u32, 0, 0]),
            Event::Blur => call(Slot::Blur, [0; 3]),
            Event::Fullscreen(on) => call(if on { Slot::FullscreenEnter } else { Slot::FullscreenExit }, [0; 3]),
            Event::Close => {
                call(Slot::Close, [0; 3]);
                return false;
            }
        }
    }
    true
}

/// Shows what is drawn and takes what has happened, without waiting.
pub fn run_once() -> bool {
    crate::canvas::show();
    window::pump(Duration::ZERO);
    let open = hand_out();
    if !open {
        // Closed while the game still loads.
        window::shut();
        forger_platform::log::flush();
        std::process::exit(0);
    }
    open
}

/// Takes what has happened and does the work that is due. False at the end.
fn turn(wait: Duration) -> bool {
    window::pump(wait);
    if !hand_out() {
        window::shut();
        return false;
    }
    let timer = TIMER.with(|t| t.borrow_mut().take_if(|t| t.due <= Instant::now()));
    if let Some(mut timer) = timer {
        (timer.work)();
        // A late timer does not catch up.
        let every = match INTERVAL.get() {
            Some(Duration::ZERO) => {
                // A phone has its own pace, see `run`.
                let rate = if cfg!(target_os = "android") { 0 } else { forger_platform::display::refresh_millihertz() };
                // In the browser requestAnimationFrame already sets the pace.
                if rate == 0 { Duration::ZERO } else { Duration::from_secs_f64(1000.0 / rate as f64) }
            }
            Some(period) => period,
            None => timer.every,
        };
        timer.due = (timer.due + every).max(Instant::now());
        TIMER.with(|t| {
            t.borrow_mut().get_or_insert(timer);
        });
        crate::canvas::show();
    }
    true
}

/// A phone draws no more pictures than it can without getting hot.
#[cfg(target_os = "android")]
pub fn run() {
    limit(Some(0));
    while turn(Duration::ZERO) {
        window::tell();
        window::next_picture();
    }
}

#[cfg(not(any(target_os = "android", target_family = "wasm")))]
pub fn run() {
    loop {
        let due = TIMER.with(|t| t.borrow().as_ref().map(|t| t.due));
        let wait = due.map_or(Duration::from_millis(16), |d| d.saturating_duration_since(Instant::now()));
        if !turn(wait) {
            return;
        }
    }
}

/// A browser calls for every picture and wants an answer soon.
#[cfg(target_family = "wasm")]
pub fn run() {
    window::each_picture(|| turn(Duration::ZERO));
}

pub fn quit() {
    window::close();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drawing_limits_do_not_round_to_whole_milliseconds() {
        for rate in [30, 60, 120] {
            let second = interval(Some(rate)) * rate;
            assert!(second.abs_diff(Duration::from_secs(1)) < Duration::from_micros(1));
        }
        assert_eq!(interval(None), Duration::ZERO);
        assert_eq!(interval(Some(0)), Duration::ZERO);
    }
}
