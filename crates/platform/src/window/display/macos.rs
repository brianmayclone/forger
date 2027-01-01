//! Core Graphics can scope a configuration to the application's lifetime.
//! AppKit still manages the window and its Space. Pixel sizes are backing
//! pixels, not the scaled desktop dimensions shown in System Settings.
use crate::display::Mode;
use std::ffi::c_void;
use std::ptr::null;
use winit::monitor::MonitorHandle;
use winit::platform::macos::MonitorHandleExtMacOS;

type Ref = *const c_void;
const APP_ONLY: u32 = 0;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGDisplayCopyDisplayMode(id: u32) -> Ref;
    fn CGDisplayCopyAllDisplayModes(id: u32, options: Ref) -> Ref;
    fn CGDisplayModeGetPixelWidth(mode: Ref) -> usize;
    fn CGDisplayModeGetPixelHeight(mode: Ref) -> usize;
    fn CGDisplayModeGetRefreshRate(mode: Ref) -> f64;
    fn CGBeginDisplayConfiguration(config: *mut Ref) -> i32;
    fn CGConfigureDisplayWithDisplayMode(config: Ref, id: u32, mode: Ref, options: Ref) -> i32;
    fn CGCancelDisplayConfiguration(config: Ref) -> i32;
    fn CGCompleteDisplayConfiguration(config: Ref, option: u32) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFArrayGetCount(array: Ref) -> isize;
    fn CFArrayGetValueAtIndex(array: Ref, index: isize) -> Ref;
    fn CFRelease(value: Ref);
}

struct Owned(Ref);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: only non-null results of Copy functions are owned.
        unsafe { CFRelease(self.0) };
    }
}

pub(super) struct Restore(u32, Owned);

fn set(id: u32, mode: Ref) -> bool {
    let mut config = null();
    // SAFETY: mode remains alive through completion. Every successful begin
    // transfers the configuration exactly once to cancel or complete.
    unsafe {
        if CGBeginDisplayConfiguration(&mut config) != 0 {
            return false;
        }
        if CGConfigureDisplayWithDisplayMode(config, id, mode, null()) != 0 {
            CGCancelDisplayConfiguration(config);
            return false;
        }
        CGCompleteDisplayConfiguration(config, APP_ONLY) == 0
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        if !set(self.0, self.1 .0) {
            crate::say!("cannot restore display mode");
        }
    }
}

pub(super) fn change(monitor: &MonitorHandle, mode: Mode) -> Result<Option<Restore>, String> {
    let id = monitor.native_id();
    // SAFETY: references are checked before use. Elements are borrowed only
    // while the array is alive. The old mode has its own retained reference.
    unsafe {
        let old = CGDisplayCopyDisplayMode(id);
        if old.is_null() {
            return Err("missing desktop mode".into());
        }
        let old = Owned(old);
        let matches = |m| {
            let hz = CGDisplayModeGetRefreshRate(m);
            let pixels = [CGDisplayModeGetPixelWidth(m) as u32, CGDisplayModeGetPixelHeight(m) as u32];
            pixels == mode.size && (hz == 0.0 || hz.round() as u32 == mode.hertz)
        };
        if matches(old.0) {
            return Ok(None);
        }
        let list = CGDisplayCopyAllDisplayModes(id, null());
        if list.is_null() {
            return Err("missing monitor".into());
        }
        let list = Owned(list);
        for i in 0..CFArrayGetCount(list.0) {
            let m = CFArrayGetValueAtIndex(list.0, i);
            if matches(m) && set(id, m) {
                return Ok(Some(Restore(id, old)));
            }
        }
        Err("display refused the requested resolution".into())
    }
}
