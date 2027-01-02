//! The window of an Android app. The activity tells in its own thread what
//! happens, the game takes it between two steps. Android may take the surface
//! or end the process at any time when the game is out of sight, so the
//! activity waits there until the world is saved.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::context::{self, Context};
use super::java;
use super::pace::Pace;
use crate::gl::Gl;
pub use crate::input::{key_named, Event};
use crate::script::{Deed, Script};

/// What the game tells about its picture, from `apps/forger/src/touch`.
/// Called only by the thread of the game.
mod game {
    unsafe extern "C" {
        pub safe fn forger_touch(on: u32);
        pub safe fn forger_scroll(rows: i32);
        pub safe fn forger_detail(level: u32);
        pub safe fn forger_pace() -> u32;
        pub safe fn forger_situation() -> u32;
        pub safe fn forger_tap(x: i32, y: i32) -> u32;
        pub safe fn forger_field(index: usize, part: usize) -> i32;
        /// Saves everything and opens the pause.
        pub safe fn forger_away();
        /// Whether the first page is open.
        pub safe fn forger_home() -> u32;
    }
}

// From touch/situation.rs.
const WORLD: u32 = 1;
const BAG: u32 = 1 << 1;
const READS: u32 = 1 << 3;
const MACHINE: u32 = 1 << 11;

/// What the activity has told.
struct Told {
    events: VecDeque<[i32; 4]>,
    /// A surface to take, null to give it back.
    surface: Option<Surface>,
    real: [u32; 2],
    density: f32,
    hertz: f32,
    /// The game is out of sight, and whether it has saved since.
    away: bool,
    rests: bool,
    has_surface: bool,
    over: bool,
}

struct Surface(context::Window);
// SAFETY: a reference that only one thread has at a time.
unsafe impl Send for Surface {}

static TOLD: Mutex<Told> = Mutex::new(Told {
    events: VecDeque::new(), surface: None, real: [0; 2], density: 1.0, hertz: 60.0, away: false, rests: false, has_surface: false, over: false,
});
static NEWS: Condvar = Condvar::new();
static HOME: AtomicU32 = AtomicU32::new(0);

fn told() -> MutexGuard<'static, Told> {
    TOLD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits for the game at most so long. Android calls an app dead after five
/// seconds without an answer.
fn wait_for(mut told: MutexGuard<'static, Told>, done: impl Fn(&Told) -> bool, most: Duration) {
    let end = Instant::now() + most;
    while !done(&told) && !told.over {
        let Some(left) = end.checked_duration_since(Instant::now()) else { return };
        told = NEWS.wait_timeout(told, left).unwrap_or_else(PoisonError::into_inner).0;
    }
}

pub fn surface(window: context::Window) {
    let mut told = told();
    if let Some(Surface(old)) = told.surface.replace(Surface(window)).filter(|s| !s.0.is_null()) {
        // SAFETY: nobody has taken it, so the reference is still here.
        unsafe { context::ANativeWindow_release(old) };
    }
    NEWS.notify_all();
    if window.is_null() {
        wait_for(told, |t| !t.has_surface, Duration::from_secs(2));
    }
}

pub fn sized(real: [u32; 2], density: f32, hertz: f32) {
    let mut told = told();
    (told.real, told.density, told.hertz) = (real, density, hertz);
    NEWS.notify_all();
}

pub fn happened(event: [i32; 4]) {
    told().events.push_back(event);
    NEWS.notify_all();
}

pub fn pause() {
    let mut told = told();
    (told.away, told.rests) = (true, false);
    NEWS.notify_all();
    wait_for(told, |t| t.rests, Duration::from_secs(3));
}

pub fn resume() {
    told().away = false;
    NEWS.notify_all();
}

pub fn at_home() -> u32 {
    HOME.load(Relaxed)
}

/// The game has ended, nobody waits for it any more.
pub fn over() {
    told().over = true;
    NEWS.notify_all();
}

struct App {
    context: Context,
    events: VecDeque<Event>,
    /// In points of the picture.
    mouse: (i32, i32),
    held: u32,
    captured: bool,
    fingers: bool,
    script: Option<Script>,
    shot: Option<std::path::PathBuf>,
    begin: Instant,
    pace: Pace,
    situation: u32,
    /// What the activity knows, to tell it only news.
    known: Option<(u32, Vec<i32>, u32)>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static SCENE: Cell<u32> = const { Cell::new(0) };
    static LAST: RefCell<Vec<fn()>> = const { RefCell::new(Vec::new()) };
}

fn with<T>(work: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|a| a.borrow_mut().as_mut().map(work))
}

impl App {
    fn now(&self) -> f64 {
        self.begin.elapsed().as_secs_f64() * 1000.0
    }

    fn button(&mut self, down: bool, button: u32) {
        self.held = if down { button } else { 0 };
        self.events.push_back(Event::Button { down, button });
    }

    fn blur(&mut self) {
        self.held = 0;
        self.events.push_back(Event::Blur);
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

    /// The numbers are those of web/events.js.
    fn event(&mut self, [kind, a, b, c]: [i32; 4]) {
        match kind {
            0 | 1 => self.events.push_back(Event::Key { down: kind == 1, key: a as u32, ch: b as u32, modifiers: c as u32 }),
            2 | 3 => self.button(kind == 3, a as u32),
            4 if !self.captured => self.mouse = (a, b),
            5 if self.captured => match self.events.back_mut() {
                Some(Event::Motion(x, y)) => (*x, *y) = (*x + a, *y + b),
                _ => self.events.push_back(Event::Motion(a, b)),
            },
            6 => self.events.push_back(Event::Wheel(a)),
            7 => self.blur(),
            9 => self.events.push_back(Event::Close),
            _ => {}
        }
    }
}

const LEVEL: &str = "detail";
/// Whether the finest way of drawing fits this phone. It takes other programs
/// for the graphics card, so it is chosen at the start: once a start before
/// has reached every detail, until it turns out to be too much.
const MIGHTY: &str = "finest";
static FINEST: AtomicU32 = AtomicU32::new(0);

fn keep(name: &str, text: &str) {
    if let Some(folder) = crate::paths::own() {
        let _ = std::fs::write(folder.join(name), text);
    }
}

fn kept(name: &str) -> Option<String> {
    std::fs::read_to_string(crate::paths::own()?.join(name)).ok()
}

/// For the game, see `has_extension`.
pub fn mighty() -> bool {
    FINEST.load(Relaxed) != 0
}

/// A phone that reaches everything gets more at the next start.
fn learn(level: u32) {
    if mighty() && level < 4 {
        keep(MIGHTY, "no");
    } else if level >= 5 && kept(MIGHTY).is_none() {
        keep(MIGHTY, "yes");
    }
}


/// The surface is there already or comes soon, and has its own size.
pub fn open(_title: &str, _width: u32, _height: u32) -> Result<(), String> {
    let context = Context::open()?;
    let asked = std::env::var("FORGER_FINEST").ok().or_else(|| kept(MIGHTY));
    FINEST.store((asked.as_deref() == Some("yes")) as u32, Relaxed);
    let pace = Pace::new(kept(LEVEL).and_then(|t| t.trim().parse().ok()), 0.0);
    game::forger_touch(1);
    let app = App {
        context, events: VecDeque::new(), mouse: (0, 0), held: 0, captured: false, fingers: true, script: Script::load(), shot: None,
        begin: Instant::now(), pace, situation: 0, known: None,
    };
    APP.with(|a| *a.borrow_mut() = Some(app));
    let mut told = told();
    while told.real[0] == 0 && !told.over {
        told = NEWS.wait(told).unwrap_or_else(PoisonError::into_inner);
    }
    Ok(())
}

/// Takes and gives back surfaces, and rests while the game is out of sight.
fn follow() {
    let mut told = told();
    loop {
        if let Some(Surface(window)) = told.surface.take() {
            with(|a| if window.is_null() { a.context.let_go() } else { a.context.take(window) });
            told.has_surface = with(|a| a.context.has_window()).unwrap_or(false);
            NEWS.notify_all();
        }
        if told.away && !told.rests {
            drop(told);
            // What is held is let go first, or it would still be held later.
            with(App::blur);
            game::forger_away();
            crate::audio::rest(true);
            crate::log::flush();
            told = self::told();
            told.rests = true;
            NEWS.notify_all();
            continue;
        }
        let closes = told.events.iter().any(|e| e[0] == 9);
        if closes || told.has_surface && !told.away {
            break;
        }
        told = NEWS.wait(told).unwrap_or_else(PoisonError::into_inner);
    }
    let rested = std::mem::take(&mut told.rests);
    drop(told);
    if rested {
        crate::audio::rest(false);
    }
}

/// Takes what has happened. Waits for nothing but to be seen again.
pub fn pump(wait: Duration) {
    follow();
    std::thread::sleep(wait.min(Duration::from_millis(50)));
    let events = std::mem::take(&mut told().events);
    if !events.is_empty() {
        with(|a| a.pace.moved(a.now()));
    }
    for event in events {
        let [kind, a, b, c] = event;
        // The game itself is asked outside of `with`, as it may call back.
        match kind {
            20 => {
                if game::forger_tap(a, b) == 0 && c > 0 {
                    with(|app| (app.button(true, c as u32), app.button(false, c as u32)));
                }
            }
            22 => game::forger_scroll(a),
            23 => {
                crate::say!("heat {a}");
                with(|app| app.pace.heat = a as u32);
            }
            30 => {
                with(|app| app.fingers = a != 0);
                game::forger_touch(a as u32);
            }
            _ => {
                with(|app| app.event(event));
            }
        }
    }
    with(App::play);
}

pub fn next_event() -> Option<Event> {
    with(|a| a.events.pop_front()).flatten()
}

/// Waits until the phone shall draw the next picture.
pub fn next_picture() {
    // Pictures of tests want everything, however long it takes.
    let asked = if std::env::var_os("FORGER_ALL").is_some() { 60 } else { game::forger_pace() };
    let screen = told().hertz as f64;
    with(|a| a.pace.screen = if screen > 20.0 { screen } else { 60.0 });
    let Some(left) = with(|a| a.pace.left(a.now(), a.situation, asked)) else { return };
    // The screen takes part of the time, the rest is not worth a nap.
    if left > 2.0 {
        std::thread::sleep(Duration::from_secs_f64((left - 1.0) / 1000.0));
    }
    let level = with(|a| a.pace.begin(a.now(), a.situation, asked).then_some(a.pace.level)).flatten();
    thread_local!(static TOLD_FIRST: Cell<bool> = const { Cell::new(false) });
    let level = if TOLD_FIRST.replace(true) { level } else { with(|a| a.pace.level) };
    if let Some(level) = level {
        crate::say!("detail {level}");
        game::forger_detail(level);
        keep(LEVEL, &level.to_string());
        if asked >= 256 {
            learn(level);
        }
    }
}

/// Tells the activity what is on the picture after every step.
pub fn tell() {
    let state = game::forger_situation();
    HOME.store(game::forger_home(), Relaxed);
    let mut fields = Vec::new();
    for i in 0..8 {
        if game::forger_field(i, 2) <= 0 {
            break;
        }
        let begin = fields.len();
        fields.push(0);
        fields.extend((0..6).map(|part| game::forger_field(i, part)));
        fields.extend((6..).map(|part| game::forger_field(i, part)).take_while(|n| *n > 0));
        fields[begin] = (fields.len() - begin - 1) as i32;
    }
    let news = with(|a| {
        a.situation = state;
        let now = Some((state, fields, point().to_bits()));
        (a.known != now).then(|| {
            a.known = now;
            a.known.clone()
        })
    });
    if let Some((state, fields, point)) = news.flatten().flatten() {
        if std::env::var_os("FORGER_TELL").is_some() {
            crate::say!("state {state}, {} per point, {} fields", f32::from_bits(point), fields.len() / 7);
        }
        java::situation(state, &fields, f32::from_bits(point));
    }
}

pub fn gl() -> Option<&'static Gl> {
    with(|a| a.context.gl)
}

pub fn sharing() -> Option<&'static crate::gl::sharing::Sharing> {
    with(|a| a.context.sharing).flatten()
}

pub fn before_the_end(work: fn()) {
    LAST.with(|l| l.borrow_mut().push(work));
}

pub fn shut() {
    for work in LAST.with(|l| std::mem::take(&mut *l.borrow_mut())) {
        work();
    }
    with(|a| a.context.let_go());
    over();
    crate::say!("everything is closed");
}

pub fn close() {
    with(|a| a.events.push_back(Event::Close));
}

/// Points of the screen for one of the picture. What the pages of the game
/// need at least, as in web/page.js.
fn scale(real: [u32; 2], density: f32, state: u32) -> f32 {
    let needs = if state & MACHINE != 0 {
        [800.0, 670.0]
    } else if state & WORLD != 0 && state & (BAG | READS) == 0 {
        [500.0, 330.0]
    } else {
        [560.0, 480.0]
    };
    density.min(real[0] as f32 / needs[0]).min(real[1] as f32 / needs[1]).max(0.5)
}

fn point() -> f32 {
    let (real, density) = {
        let told = told();
        (told.real, told.density)
    };
    scale(real, density, game::forger_situation())
}

/// Width and height of the picture.
pub fn size() -> (u32, u32) {
    let (real, k) = (points(), point());
    ((real[0] as f32 / k) as u32, (real[1] as f32 / k) as u32)
}

pub fn points() -> [u32; 2] {
    told().real
}

pub fn refresh_millihertz() -> u32 {
    (told().hertz * 1000.0) as u32
}

pub fn mouse() -> (i32, i32, u32) {
    with(|a| (a.mouse.0, a.mouse.1, a.held)).unwrap_or_default()
}

pub fn capture(on: bool) {
    with(|a| a.captured = on);
    java::capture(on);
}

/// A finished picture stays on the graphics card.
pub fn stays() -> bool {
    true
}

pub fn scene(texture: u32, _width: u32, _height: u32) {
    SCENE.set(texture);
}

/// Brings a finished picture to the screen.
pub fn show(pixels: &[u32], size: (u32, u32)) {
    let lives = with(|a| {
        if !a.context.has_window() {
            return true;
        }
        let mut shot = a.shot.is_some().then(Default::default);
        let lives = a.context.show(SCENE.get(), pixels, size, shot.as_mut());
        if let (Some(path), Some((width, all))) = (a.shot.take(), shot) {
            match crate::picture::save(&path, width, &all) {
                Ok(()) => crate::say!("saved {}", path.display()),
                Err(e) => crate::say!("could not save {}: {e}", path.display()),
            }
        }
        lives
    });
    if lives == Some(false) {
        crate::say!("Android has taken the graphics away, the game starts again");
        game::forger_away();
        crate::log::flush();
        over();
        java::again();
        loop {
            std::thread::park();
        }
    }
}
