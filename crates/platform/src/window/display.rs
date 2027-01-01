//! Main-thread display state. Never persist a platform monitor handle across
//! a disconnect. Re-resolve the stored key for each settings change.
use super::with;
use crate::display::{Mode, Screen, Shape};
use std::time::{Duration, Instant};
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::{MonitorHandle, VideoModeHandle};
use winit::window::{Fullscreen, Window};

#[cfg_attr(target_os = "linux", path = "display/randr.rs")]
#[cfg_attr(target_os = "macos", path = "display/macos.rs")]
#[cfg_attr(windows, path = "display/windows.rs")]
mod system;

fn key(m: &MonitorHandle) -> String {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::MonitorHandleExtMacOS;
        return format!("display-{}", m.native_id());
    }
    #[cfg(not(target_os = "macos"))]
    m.name().unwrap_or_else(|| format!("output-{}-{}", m.position().x, m.position().y))
}

fn mode(v: &VideoModeHandle) -> Mode {
    Mode {
        size: v.size().into(),
        hertz: (v.refresh_rate_millihertz() + 500) / 1000,
    }
}

pub fn screens() -> Vec<Screen> {
    with(|p| {
        let open = p.app.open.as_mut()?;
        // The menu asks on every frame. Enumerating all native modes,
        // especially Retina timings, is much slower than cloning this list.
        if let Some((at, cached)) = &open.display.catalog {
            if at.elapsed() < Duration::from_secs(1) {
                return Some(cached.clone());
            }
        }
        let current = open.window.current_monitor();
        let mut monitors: Vec<_> = open.window.available_monitors().collect();
        monitors.sort_by_key(|m| (Some(m) != current.as_ref(), m.position().x, m.position().y));
        let screens: Vec<_> = monitors
            .into_iter()
            .map(|m| {
                let mut modes: Vec<_> = m.video_modes().map(|v| mode(&v)).collect();
                modes.sort_unstable();
                modes.dedup();
                Screen {
                    key: key(&m),
                    name: m.name().unwrap_or_else(|| key(&m)),
                    size: m.size().into(),
                    modes,
                }
            })
            .collect();
        open.display.catalog = Some((Instant::now(), screens.clone()));
        Some(screens)
    })
    .flatten()
    .unwrap_or_default()
}

pub fn points() -> [u32; 2] {
    with(|p| p.app.open.as_ref().map(|o| o.window.inner_size().into()))
        .flatten()
        .unwrap_or_default()
}

pub fn shape() -> Shape {
    with(|p| p.app.open.as_ref().map(|o| o.display.shape)).flatten().unwrap_or_default()
}

/// Cached on the window thread to avoid a display-server round trip per picture.
pub fn refresh_millihertz() -> u32 {
    with(|p| p.app.open.as_ref().map(|o| o.display.rate)).flatten().unwrap_or(60_000)
}

pub fn changes_modes() -> bool {
    with(|p| p.app.open.as_ref().is_some_and(|o| o.display.exclusive)).unwrap_or(false)
}

pub fn wear(want: Shape, screen: Option<&str>, resolution: Option<Mode>) -> Result<Shape, String> {
    with(|p| {
        let open = p.app.open.as_mut()?;
        let before = open.display.shape;
        let result = open.display.apply(&open.window, want, screen, resolution);
        if before != open.display.shape {
            p.app
                .events
                .push_back(super::Event::Fullscreen(open.display.shape != Shape::Window));
        }
        Some(result)
    })
    .flatten()
    .ok_or_else(|| "window is closed".to_string())?
}

struct Placement {
    position: Option<PhysicalPosition<i32>>,
    size: PhysicalSize<u32>,
    maximized: bool,
}

impl Placement {
    fn restore(self, w: &Window, target: Option<&MonitorHandle>) {
        if let Some(m) = target {
            let origin = m.position();
            let size = m.size();
            w.set_outer_position(PhysicalPosition::new(
                origin.x + (size.width.saturating_sub(self.size.width) / 2) as i32,
                origin.y + (size.height.saturating_sub(self.size.height) / 2) as i32,
            ));
        } else if let Some(pos) = self.position {
            if w.available_monitors().any(|m| {
                let x = pos.x - m.position().x;
                let y = pos.y - m.position().y;
                x + self.size.width as i32 > 0
                    && y + self.size.height as i32 > 0
                    && x < m.size().width as i32
                    && y < m.size().height as i32
            }) {
                w.set_outer_position(pos);
            }
        }
        if self.maximized {
            w.set_maximized(true);
        } else {
            let _ = w.request_inner_size(self.size);
        }
    }
}

pub(super) struct State {
    shape: Shape,
    exclusive: bool,
    placement: Option<Placement>,
    active: Option<String>,
    last: Option<(Shape, String, Option<Mode>)>,
    check: Instant,
    rate: u32,
    guard: Option<system::Restore>,
    catalog: Option<(Instant, Vec<Screen>)>,
}

impl State {
    pub(super) fn new(_events: &ActiveEventLoop) -> Self {
        #[cfg(target_os = "linux")]
        use winit::platform::wayland::ActiveEventLoopExtWayland;
        Self {
            shape: Shape::Window,
            #[cfg(target_os = "linux")]
            exclusive: !_events.is_wayland() && system::available(),
            #[cfg(not(target_os = "linux"))]
            exclusive: true,
            placement: None,
            active: None,
            last: None,
            check: Instant::now(),
            guard: None,
            rate: 60_000,
            catalog: None,
        }
    }

    pub(super) fn toggle(&mut self, w: &Window) -> Result<bool, String> {
        if self.shape != Shape::Window {
            let last = self.last.clone();
            self.apply(w, Shape::Window, None, None)?;
            self.last = last;
            return Ok(false);
        }
        if let Some((shape, key, mode)) = self.last.clone() {
            self.apply(w, shape, Some(&key), mode)?;
        } else {
            self.apply(w, Shape::Full, None, None)?;
        }
        Ok(true)
    }

    pub(super) fn close(&mut self, w: &Window) {
        if self.shape != Shape::Window {
            w.set_fullscreen(None);
        }
        self.guard.take();
    }

    pub(super) fn poll(&mut self, w: &Window) -> Option<bool> {
        if self.check.elapsed() < Duration::from_secs(1) {
            return None;
        }
        self.check = Instant::now();
        self.rate = w
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz())
            .filter(|hz| *hz >= 1_000)
            .unwrap_or(60_000);
        // Native controls (notably the Mac green button and Escape) can
        // change fullscreen independently of the game's keyboard events.
        let full = w.fullscreen().is_some();
        if full != (self.shape != Shape::Window) {
            self.last = None;
            self.guard.take();
            self.placement = None;
            self.shape = if full { Shape::Full } else { Shape::Window };
            self.active = if full { w.current_monitor().as_ref().map(key) } else { None };
            return Some(full);
        }
        let id = self.active.as_ref()?;
        if w.available_monitors().any(|m| key(&m) == *id) {
            return None;
        }
        self.apply(w, Shape::Borderless, None, None).ok().map(|_| true)
    }

    fn apply(&mut self, w: &Window, mut want: Shape, output: Option<&str>, resolution: Option<Mode>) -> Result<Shape, String> {
        self.catalog = None;
        let monitors: Vec<_> = w.available_monitors().collect();
        let selected = output.and_then(|id| monitors.iter().find(|m| key(m) == id));
        if want != Shape::Window && output.is_some() && selected.is_none() {
            want = Shape::Borderless;
        }
        let current = w.current_monitor();
        let monitor = selected
            .or_else(|| monitors.iter().find(|m| Some(*m) == current.as_ref()))
            .or_else(|| monitors.first())
            .ok_or("no available monitor")?;
        if want == Shape::Window {
            self.close(w);
            if let Some(place) = self.placement.take() {
                place.restore(w, selected.filter(|m| Some(*m) != current.as_ref()));
            } else if selected.is_some() && current.as_ref() != selected {
                Placement {
                    position: None,
                    size: w.inner_size(),
                    maximized: w.is_maximized(),
                }
                .restore(w, selected);
            }
            self.last = None;
            self.active = None;
            self.shape = Shape::Window;
            return Ok(self.shape);
        }
        let requested = resolution.filter(|_| want == Shape::Full && self.exclusive);
        let video = requested.and_then(|v| {
            monitor
                .video_modes()
                .filter(|h| mode(h) == v)
                .max_by_key(|h| (h.bit_depth(), h.refresh_rate_millihertz()))
        });
        if requested.is_some() && video.is_none() {
            want = Shape::Borderless;
        }
        let id = key(monitor);
        let choice = (want, id.clone(), video.as_ref().map(mode));
        if self.shape == want && self.last.as_ref() == Some(&choice) {
            return Ok(want);
        }
        let place = Placement {
            position: w.outer_position().ok(),
            size: w.inner_size(),
            maximized: w.is_maximized(),
        };
        // Release A before applying B. Never keep a cached success for A
        // if B is refused, otherwise the confirmation rollback skips A.
        self.guard.take();
        self.last = None;
        if let Some(v) = video {
            match system::change(monitor, mode(&v)) {
                Ok(guard) => self.guard = guard,
                Err(why) => {
                    if self.shape != Shape::Window {
                        self.shape = Shape::Borderless;
                    }
                    return Err(why);
                }
            }
        }
        self.placement.get_or_insert(place);
        let full = Fullscreen::Borderless(Some(monitor.clone()));
        w.set_fullscreen(Some(full));
        self.check = Instant::now();
        self.active = Some(id);
        self.shape = want;
        self.last = Some(choice);
        Ok(want)
    }
}
