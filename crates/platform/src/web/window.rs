//! The page as the window of the game. The game runs in a worker, the page
//! tells it what happens, see `web/worker.js`.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::Duration;

use crate::bands::{changes, Sums, BANDS};
use crate::gl::Gl;
pub use crate::input::{key_named, Event};
use crate::script::{Deed, Script};

/// Functions of the page.
mod page {
    #[link(wasm_import_module = "forger")]
    extern "C" {
        /// Points of the picture, width and height.
        pub fn size(out: *mut [u32; 2]);
        pub fn points(out: *mut [u32; 2]);
        pub fn capture(on: u32);
        pub fn fullscreen(on: u32);
        /// The texture that lies below what `show` brings.
        pub fn scene(texture: u32, width: u32, height: u32);
        /// ARGB, weakened by its alpha. Of 32 equal bands from top to bottom
        /// those with a bit in `changed` differ from the time before.
        pub fn show(pixels: *const u32, width: u32, height: u32, changed: u32);
        /// Keeps what was shown last.
        pub fn save_picture(name: *const u8, len: usize);
        /// Leaves the program without cleaning up. From now on the page calls
        /// `forger_picture`.
        pub fn run() -> !;
    }
}

#[derive(Default)]
struct Page {
    events: VecDeque<Event>,
    /// In points of the picture.
    mouse: (i32, i32),
    held: u32,
    captured: bool,
    fullscreen: bool,
    script: Option<Script>,
    shot: Option<std::path::PathBuf>,
}

thread_local! {
    static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
    static EACH: Cell<Option<fn() -> bool>> = const { Cell::new(None) };
}

fn with<T>(work: impl FnOnce(&mut Page) -> T) -> Option<T> {
    PAGE.with(|p| p.borrow_mut().as_mut().map(work))
}

impl Page {
    fn button(&mut self, down: bool, button: u32) {
        self.held = if down { button } else { 0 };
        self.events.push_back(Event::Button { down, button });
    }

    fn play(&mut self) {
        while let Some(deed) = self.shot.is_none().then(|| self.script.as_mut()?.next()).flatten() {
            match deed {
                Deed::Input(Event::Button { down, button }) => self.button(down, button),
                Deed::Input(event) => self.events.push_back(event),
                Deed::Move(x, y) => self.mouse = (x, y),
                Deed::Picture(path) => self.shot = Some(path),
            }
        }
    }
}

/// The page is there already and has its own size.
pub fn open(_title: &str, _width: u32, _height: u32) -> Result<(), String> {
    PAGE.with(|p| *p.borrow_mut() = Some(Page { script: Script::load(), ..Page::default() }));
    let gl = Gl;
    crate::say!("graphics: {} | {} | {}", gl.text(crate::gl::VENDOR), gl.text(crate::gl::RENDERER), gl.text(crate::gl::VERSION));
    Ok(())
}

/// Nothing can arrive while the game works, so there is nothing to wait for.
pub fn pump(_wait: Duration) {
    with(Page::play);
}

/// Something has happened on the page. The numbers are those in `worker.js`.
#[no_mangle]
pub extern "C" fn forger_event(kind: u32, a: i32, b: i32, c: i32) {
    with(|p| match kind {
        0 | 1 => p.events.push_back(Event::Key { down: kind == 1, key: a as u32, ch: b as u32, modifiers: c as u32 }),
        2 | 3 => p.button(kind == 3, a as u32),
        4 if !p.captured => p.mouse = (a, b),
        5 if p.captured => match p.events.back_mut() {
            Some(Event::Motion(x, y)) => (*x, *y) = (*x + a, *y + b),
            _ => p.events.push_back(Event::Motion(a, b)),
        },
        6 => p.events.push_back(Event::Wheel(a)),
        7 => {
            p.held = 0;
            p.events.push_back(Event::Blur);
        }
        8 => {
            p.fullscreen = a != 0;
            p.events.push_back(Event::Fullscreen(p.fullscreen));
        }
        9 => p.events.push_back(Event::Close),
        _ => {}
    });
}

pub fn next_event() -> Option<Event> {
    with(|p| p.events.pop_front()).flatten()
}

pub fn gl() -> Option<&'static Gl> {
    with(|_| &Gl)
}

/// Calls `work` for every picture of the screen until it says false.
pub fn each_picture(work: fn() -> bool) -> ! {
    EACH.set(Some(work));
    // SAFETY: what is on the stack stays there, nobody uses it any more.
    unsafe { page::run() }
}

/// False once the game is over.
#[no_mangle]
pub extern "C" fn forger_picture() -> u32 {
    let goes_on = EACH.get().is_some_and(|work| work());
    if !goes_on {
        EACH.set(None);
    }
    goes_on as u32
}

thread_local! {
    static LAST: RefCell<Vec<fn()>> = const { RefCell::new(Vec::new()) };
}

pub fn before_the_end(work: fn()) {
    LAST.with(|l| l.borrow_mut().push(work));
}

pub fn shut() {
    for work in LAST.with(|l| std::mem::take(&mut *l.borrow_mut())) {
        work();
    }
    crate::say!("everything is closed");
}

pub fn close() {
    with(|p| p.events.push_back(Event::Close));
}

/// Width and height of the picture.
pub fn size() -> (u32, u32) {
    let mut out = [0; 2];
    // SAFETY: writes two numbers.
    unsafe { page::size(&mut out) };
    (out[0], out[1])
}

pub fn web_points() -> [u32; 2] {
    let mut out = [0; 2];
    // SAFETY: the worker writes exactly two unsigned dimensions.
    unsafe { page::points(&mut out) };
    out
}

/// Where the mouse is and which button is held.
pub fn mouse() -> (i32, i32, u32) {
    with(|p| (p.mouse.0, p.mouse.1, p.held)).unwrap_or_default()
}

/// Hides the mouse and reports only its way.
pub fn capture(on: bool) {
    with(|p| p.captured = on);
    // SAFETY: only a message to the page.
    unsafe { page::capture(on as u32) };
}

/// A finished picture stays on the graphics card.
pub fn stays() -> bool {
    true
}

/// Only the page can change this. Wait for Event::Fullscreen, including
/// when the browser has refused the request or the player pressed Escape.
pub fn web_fullscreen(full: bool) {
    // SAFETY: only a message to the page.
    unsafe { page::fullscreen(full as u32) };
}

pub fn web_is_fullscreen() -> bool {
    with(|p| p.fullscreen).unwrap_or(false)
}

/// The finished picture of the game, as the number of its texture.
pub fn scene(texture: u32, width: u32, height: u32) {
    // SAFETY: only numbers.
    unsafe { page::scene(texture, width, height) };
}

/// Brings what lies over the picture to the page.
pub fn show(pixels: &[u32], (width, height): (u32, u32)) {
    if pixels.is_empty() || pixels.len() != (width * height) as usize {
        return;
    }
    thread_local! {
        static BEFORE: RefCell<Sums> = const { RefCell::new([0; BANDS as usize]) };
    }
    let changed = BEFORE.with_borrow_mut(|before| changes(before, pixels, width, height));
    // SAFETY: the page reads as many points as there are.
    unsafe { page::show(pixels.as_ptr(), width, height, changed) };
    if let Some(path) = with(|p| p.shot.take()).flatten() {
        let name = path.to_string_lossy();
        // SAFETY: as above.
        unsafe { page::save_picture(name.as_ptr(), name.len()) };
        crate::say!("saved {name}");
    }
}
