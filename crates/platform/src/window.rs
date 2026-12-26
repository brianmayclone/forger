//! The window of the game with keyboard and mouse. All of this belongs to
//! the main thread, as macOS demands.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Duration;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowAttributes, WindowId};

use crate::context::Context;
use crate::gl::Gl;
use crate::script::{Deed, Script};

/// Keys as libanyui numbers them. Others have the number of their letter.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Key { down: bool, key: u32, ch: u32, modifiers: u32 },
    /// 1 is left, 2 right and 3 the wheel.
    Button { down: bool, button: u32 },
    /// Way of the mouse while the game holds it.
    Motion(i32, i32),
    Wheel(i32),
    Blur,
    Fullscreen(bool),
    Close,
}

/// Number and letter of keys that have a name.
pub fn key_named(name: &str) -> Option<(u32, u32)> {
    Some(match name {
        "Enter" => (0x100, 0),
        "Backspace" => (0x101, 0),
        "Tab" => (0x102, 0),
        "Escape" => (0x103, 0),
        "Space" => (0x104, ' ' as u32),
        "ArrowUp" => (0x105, 0),
        "ArrowDown" => (0x106, 0),
        "ArrowLeft" => (0x107, 0),
        "ArrowRight" => (0x108, 0),
        "Delete" => (0x120, 0),
        "Home" => (0x121, 0),
        "End" => (0x122, 0),
        "PageUp" => (0x123, 0),
        "PageDown" => (0x124, 0),
        _ => {
            let n: u32 = name.strip_prefix('F')?.parse().ok()?;
            ((1..=12).contains(&n).then_some(0x13F + n)?, 0)
        }
    })
}

fn key_of(key: &Key) -> Option<(u32, u32)> {
    match key {
        Key::Named(NamedKey::Space) => key_named("Space"),
        Key::Named(named) => key_named(&format!("{named:?}")),
        Key::Character(text) => text.chars().next().map(|c| (c as u32, c as u32)),
        _ => None,
    }
}

struct Open {
    window: Window,
    context: Context,
}

struct App {
    title: String,
    wanted: (u32, u32),
    open: Option<Open>,
    failed: Option<String>,
    events: VecDeque<Event>,
    modifiers: ModifiersState,
    /// In points of the picture.
    mouse: (i32, i32),
    held: u32,
    focused: bool,
    captured: bool,
    /// Parts of points the mouse has moved.
    rest: (f64, f64),
    wheel: f64,
    script: Option<Script>,
    shot: Option<std::path::PathBuf>,
}

/// Points of the screen for one of the picture. Whole numbers stay sharp.
fn factor(window: &Window) -> f64 {
    window.scale_factor().round().max(1.0)
}

impl App {
    fn toggle_fullscreen(&mut self) {
        let Some(open) = &self.open else { return };
        let full = open.window.fullscreen().is_none();
        open.window.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
        self.events.push_back(Event::Fullscreen(full));
    }

    fn key(&mut self, event: &KeyEvent) {
        let down = event.state == ElementState::Pressed;
        let enter = event.physical_key == PhysicalKey::Code(KeyCode::Enter) && self.modifiers.alt_key();
        if enter || event.physical_key == PhysicalKey::Code(KeyCode::F11) {
            if down && !event.repeat {
                self.toggle_fullscreen();
            }
            return;
        }
        let Some((key, ch)) = key_of(&event.logical_key) else { return };
        let m = self.modifiers;
        let modifiers = m.shift_key() as u32 | (m.control_key() as u32) << 1 | (m.alt_key() as u32) << 2;
        self.events.push_back(Event::Key { down, key, ch, modifiers });
    }

    fn button(&mut self, down: bool, button: u32) {
        self.held = if down { button } else { 0 };
        self.events.push_back(Event::Button { down, button });
    }

    fn hold(&mut self) {
        let Some(Open { window, .. }) = &self.open else { return };
        let hold = self.captured && self.focused;
        window.set_cursor_visible(!hold);
        let ways: &[_] = if hold { &[CursorGrabMode::Locked, CursorGrabMode::Confined] } else { &[CursorGrabMode::None] };
        if ways.iter().all(|way| window.set_cursor_grab(*way).is_err()) {
            crate::say!("the system does not let the game hold the mouse");
        }
        self.rest = (0.0, 0.0);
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

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_some() || self.failed.is_some() {
            return;
        }
        let size = LogicalSize::new(self.wanted.0, self.wanted.1);
        let window = WindowAttributes::default().with_title(&self.title).with_inner_size(size).with_min_inner_size(LogicalSize::new(480, 360));
        match Context::open(events, system_attributes(window)) {
            Ok((window, context)) => self.open = Some(Open { window, context }),
            Err(why) => self.failed = Some(why),
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.events.push_back(Event::Close),
            WindowEvent::Resized(size) => {
                if let Some(open) = &self.open {
                    open.context.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    self.held = 0;
                    self.events.push_back(Event::Blur);
                }
                self.hold();
            }
            WindowEvent::ModifiersChanged(m) => self.modifiers = m.state(),
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                // Keys held while the window gets the focus were meant for others.
                if !(is_synthetic && event.state == ElementState::Pressed) {
                    self.key(&event);
                }
            }
            WindowEvent::CursorMoved { position: PhysicalPosition { x, y }, .. } if !self.captured => {
                let k = self.open.as_ref().map_or(1.0, |o| factor(&o.window));
                self.mouse = ((x / k) as i32, (y / k) as i32);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => 1,
                    MouseButton::Right => 2,
                    MouseButton::Middle => 3,
                    _ => return,
                };
                self.button(state == ElementState::Pressed, button);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.wheel += match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(p) => p.y / 40.0,
                };
                if self.wheel.abs() >= 1.0 {
                    self.events.push_back(Event::Wheel(self.wheel as i32));
                    self.wheel = self.wheel.fract();
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (DeviceEvent::MouseMotion { delta: (x, y) }, true) = (event, self.captured && self.focused) {
            let (x, y) = (self.rest.0 + x, self.rest.1 + y);
            self.rest = (x.fract(), y.fract());
            let way = (x as i32, y as i32);
            match self.events.back_mut() {
                Some(Event::Motion(a, b)) => (*a, *b) = (*a + way.0, *b + way.1),
                _ if way != (0, 0) => self.events.push_back(Event::Motion(way.0, way.1)),
                _ => {}
            }
        }
    }
}

/// The name by which Linux desktops find the symbol of the window.
#[cfg(target_os = "linux")]
fn system_attributes(window: WindowAttributes) -> WindowAttributes {
    use winit::platform::{wayland, x11};
    let window = wayland::WindowAttributesExtWayland::with_name(window, "forger", "forger");
    x11::WindowAttributesExtX11::with_name(window, "forger", "forger")
}

/// Windows takes the symbol from the program itself, see the crate `game`.
#[cfg(windows)]
fn system_attributes(window: WindowAttributes) -> WindowAttributes {
    use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
    let icon = winit::window::Icon::from_resource(1, None).ok();
    window.with_taskbar_icon(icon.clone()).with_window_icon(icon)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn system_attributes(window: WindowAttributes) -> WindowAttributes {
    window
}

struct Platform {
    events: EventLoop<()>,
    app: App,
}

thread_local! {
    static PLATFORM: RefCell<Option<Platform>> = const { RefCell::new(None) };
}

fn with<T>(work: impl FnOnce(&mut Platform) -> T) -> Option<T> {
    PLATFORM.with(|p| p.borrow_mut().as_mut().map(work))
}

/// Another size for the window, as in `FORGER_SIZE=1600x900`.
fn wanted_size() -> Option<(u32, u32)> {
    let text = std::env::var("FORGER_SIZE").ok()?;
    let (w, h) = text.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// Opens the window. Its content is `width` by `height` points large.
pub fn open(title: &str, width: u32, height: u32) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| e.to_string())?;
    let app = App {
        title: title.into(),
        wanted: wanted_size().unwrap_or((width, height)),
        open: None,
        failed: None,
        events: VecDeque::new(),
        modifiers: ModifiersState::empty(),
        mouse: (0, 0),
        held: 0,
        focused: true,
        captured: false,
        rest: (0.0, 0.0),
        wheel: 0.0,
        script: Script::load(),
        shot: None,
    };
    PLATFORM.with(|p| *p.borrow_mut() = Some(Platform { events, app }));
    for _ in 0..100 {
        pump(Duration::from_millis(10));
        let done = with(|p| match p.app.failed.take() {
            Some(why) => Some(Err(why)),
            None => p.app.open.is_some().then_some(Ok(())),
        });
        if let Some(done) = done.flatten() {
            return done;
        }
    }
    Err("the system opened no window".into())
}

/// Takes what has happened, waits for it at most this long.
pub fn pump(wait: Duration) {
    with(|p| {
        p.events.pump_app_events(Some(wait), &mut p.app);
        p.app.play();
    });
}

pub fn next_event() -> Option<Event> {
    with(|p| p.app.events.pop_front()).flatten()
}

pub fn gl() -> Option<&'static Gl> {
    with(|p| p.app.open.as_ref().map(|o| o.context.gl)).flatten()
}

/// The part of OpenGL that takes memory of others, if there is one.
pub fn sharing() -> Option<&'static crate::gl::sharing::Sharing> {
    with(|p| p.app.open.as_ref().and_then(|o| o.context.sharing)).flatten()
}

thread_local! {
    static LAST: RefCell<Vec<fn()>> = const { RefCell::new(Vec::new()) };
}

/// This happens before the window goes, for everything that uses the card.
pub fn before_the_end(work: fn()) {
    LAST.with(|l| l.borrow_mut().push(work));
}

/// Gives everything back while the program still runs. Left to the end of the
/// process, Windows unloads the driver first, and that crashes or hangs.
pub fn shut() {
    for work in LAST.with(|l| std::mem::take(&mut *l.borrow_mut())) {
        work();
    }
    let Some(Platform { events, mut app }) = PLATFORM.with(|p| p.borrow_mut().take()) else { return };
    if let Some(Open { window, context }) = app.open.take() {
        // OpenGL belongs to the window and goes first.
        context.close();
        drop(window);
    }
    drop(events);
    crate::say!("everything is closed");
}

/// The game ends as if the window was closed.
pub fn close() {
    with(|p| p.app.events.push_back(Event::Close));
}

/// Width and height of the picture.
pub fn size() -> (u32, u32) {
    let size = with(|p| {
        let window = &p.app.open.as_ref()?.window;
        let (size, k) = (window.inner_size(), factor(window));
        Some(((size.width as f64 / k) as u32, (size.height as f64 / k) as u32))
    });
    size.flatten().unwrap_or_default()
}

/// Where the mouse is and which button is held.
pub fn mouse() -> (i32, i32, u32) {
    with(|p| (p.app.mouse.0, p.app.mouse.1, p.app.held)).unwrap_or_default()
}

/// Hides the mouse and reports only its way.
pub fn capture(on: bool) {
    with(|p| {
        p.app.captured = on;
        p.app.hold();
    });
}

/// Brings a finished picture to the window.
pub fn show(pixels: &[u32], size: (u32, u32)) {
    with(|p| {
        let Some(open) = &mut p.app.open else { return };
        let real = open.window.inner_size();
        let mut shot = p.app.shot.is_some().then(Vec::new);
        open.window.pre_present_notify();
        open.context.show(pixels, size, (real.width, real.height), shot.as_mut());
        if let (Some(path), Some(shot)) = (p.app.shot.take(), shot) {
            match crate::picture::save(&path, real.width, &shot) {
                Ok(()) => crate::say!("saved {}", path.display()),
                Err(e) => crate::say!("could not save {}: {e}", path.display()),
            }
        }
    });
}
