//! The picture of the window in memory. Drawing follows the canvas of
//! libanyui: only text is blended, everything else replaces what was there.

use std::cell::UnsafeCell;

use crate::events::{on, Slot};

struct Pixels {
    argb: Vec<u32>,
    width: u32,
    height: u32,
    changed: bool,
}

struct Shared(UnsafeCell<Pixels>);
// SAFETY: `pixels` checks that only the thread of the window gets here.
unsafe impl Sync for Shared {}
static PIXELS: Shared = Shared(UnsafeCell::new(Pixels { argb: Vec::new(), width: 0, height: 0, changed: false }));

fn pixels() -> &'static mut Pixels {
    static OWNER: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();
    let me = std::thread::current().id();
    assert!(*OWNER.get_or_init(|| me) == me, "only the thread of the window draws");
    // SAFETY: one thread, and no function here calls back while it draws.
    unsafe { &mut *PIXELS.0.get() }
}

/// Follow the size of the window.
pub fn fit() {
    let (w, h) = forger_platform::window::size();
    let p = pixels();
    if w > 0 && h > 0 && (w, h) != (p.width, p.height) {
        (p.width, p.height) = (w, h);
        p.argb.clear();
        p.argb.resize((w * h) as usize, 0xFF000000);
    }
}

pub fn show() {
    let p = pixels();
    if std::mem::take(&mut p.changed) {
        forger_platform::window::show(&p.argb, (p.width, p.height));
    }
}

impl Pixels {
    fn set(&mut self, x: i32, y: i32, color: u32) {
        if x >= 0 && y >= 0 && x < self.width as i32 && y < self.height as i32 {
            self.argb[y as usize * self.width as usize + x as usize] = color | SOLID;
        }
    }

    fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let (left, right) = (x.max(0), (x + w).min(self.width as i32));
        for row in y.max(0)..(y + h).min(self.height as i32) {
            if left < right {
                let start = row as usize * self.width as usize;
                self.argb[start + left as usize..start + right as usize].fill(color | SOLID);
            }
        }
    }

    /// Bresenham's line.
    fn line(&mut self, from: [i32; 2], to: [i32; 2], mut dot: impl FnMut(&mut Self, i32, i32)) {
        let [mut x, mut y] = from;
        let (dx, dy) = ((to[0] - x).abs(), -(to[1] - y).abs());
        let (sx, sy) = ((to[0] - x).signum(), (to[1] - y).signum());
        let mut off = dx + dy;
        loop {
            dot(self, x, y);
            if [x, y] == to {
                return;
            }
            let twice = 2 * off;
            if twice >= dy {
                off += dy;
                x += sx;
            }
            if twice <= dx {
                off += dx;
                y += sy;
            }
        }
    }
}

/// What replaces points covers them, also over a picture that lies below.
const SOLID: u32 = 0xFF00_0000;

#[derive(Clone, Copy)]
pub struct Canvas(());

impl Canvas {
    pub fn new(_width: u32, _height: u32) -> Self {
        Self(())
    }

    pub fn set_dock(&self, _dock: u32) {}

    pub fn set_console_input(&self) {}

    pub fn focus(&self) {}

    pub fn get_stride(&self) -> u32 {
        pixels().width
    }

    pub fn get_height(&self) -> u32 {
        pixels().height
    }

    /// Stays valid until the window changes its size, between two pictures.
    pub fn get_buffer(&self) -> *mut u32 {
        let p = pixels();
        p.changed = true;
        p.argb.as_mut_ptr()
    }

    pub fn copy_pixels_from(&self, from: &[u32]) {
        let p = pixels();
        p.changed = true;
        let n = from.len().min(p.argb.len());
        p.argb[..n].copy_from_slice(&from[..n]);
        if forger_platform::window::stays() {
            p.argb[..n].iter_mut().for_each(|c| *c |= SOLID);
        }
    }

    /// Also with a colour that can be seen through.
    pub fn clear(&self, color: u32) {
        let p = pixels();
        p.changed = true;
        p.argb.fill(color);
    }

    pub fn fill_rect(&self, x: i32, y: i32, w: u32, h: u32, color: u32) {
        pixels().fill(x, y, w as i32, h as i32, color);
    }

    pub fn draw_rect(&self, x: i32, y: i32, w: u32, h: u32, color: u32, thickness: u32) {
        let (p, w, h, t) = (pixels(), w as i32, h as i32, thickness as i32);
        let inner = (h - 2 * t).max(0);
        p.fill(x, y, w, t, color);
        p.fill(x, y + h - t, w, t, color);
        p.fill(x, y + t, t, inner, color);
        p.fill(x + w - t, y + t, t, inner, color);
    }

    pub fn draw_line(&self, x0: i32, y0: i32, x1: i32, y1: i32, color: u32) {
        pixels().line([x0, y0], [x1, y1], |p, x, y| p.set(x, y, color));
    }

    pub fn draw_thick_line(&self, x0: i32, y0: i32, x1: i32, y1: i32, color: u32, thickness: u32) {
        let r = thickness as i32 / 2;
        pixels().line([x0, y0], [x1, y1], |p, x, y| {
            for dy in -r..=r {
                let half = ((r * r - dy * dy) as f32).sqrt() as i32;
                p.fill(x - half, y + dy, 2 * half + 1, 1, color);
            }
        });
    }

    pub fn draw_text(&self, x: i32, y: i32, color: u32, font: u32, size: u16, text: &str) {
        let p = pixels();
        crate::fonts::draw(&mut p.argb, p.width as i32, [x, y], color, font, size, text);
    }

    pub fn get_mouse(&self) -> (i32, i32, u32) {
        forger_platform::window::mouse()
    }

    pub fn on_mouse_down(&self, mut f: impl FnMut(i32, i32, u32) + 'static) {
        on(Slot::MouseDown, move |[x, y, button]| f(x as i32, y as i32, button));
    }

    pub fn on_mouse_up(&self, mut f: impl FnMut(i32, i32, u32) + 'static) {
        on(Slot::MouseUp, move |[x, y, button]| f(x as i32, y as i32, button));
    }

    pub fn on_mouse_delta(&self, mut f: impl FnMut(i32, i32) + 'static) {
        on(Slot::Motion, move |[x, y, _]| f(x as i32, y as i32));
    }

    pub fn on_wheel(&self, mut f: impl FnMut(i32) + 'static) {
        on(Slot::Wheel, move |[by, ..]| f(by as i32));
    }
}
