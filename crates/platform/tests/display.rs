//! Run on a private Xvfb screen with an EWMH window manager and
//! FORGER_TEST_DISPLAY=1. Never switch modes on the developer's desktop.

#[cfg(target_os = "linux")]
fn main() {
    use forger_platform::display::{changes_modes, points, screens, shape, wear, Mode, Shape};
    use forger_platform::window;
    use std::time::{Duration, Instant};

    // X11 resize notifications arrive asynchronously. Check the real drawable
    // over several event pumps, not just the requested state immediately after wear.
    fn settled(expected: Shape, pixels: [u32; 2]) {
        let start = Instant::now();
        let mut stable = None;
        loop {
            window::pump(Duration::from_millis(10));
            if shape() == expected && points() == pixels {
                if stable.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(100) {
                    break;
                }
            } else {
                stable = None;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "expected {expected:?} {pixels:?}, got {:?} {:?}",
                shape(),
                points()
            );
        }
    }

    if std::env::var("FORGER_TEST_DISPLAY").as_deref() != Ok("1") {
        println!("display test skipped (needs a private X11 display with a window manager)");
        return;
    }
    window::open("Forger window test", 640, 480).unwrap();
    let original = points();
    settled(Shape::Window, original);
    assert!(changes_modes());
    let screens = screens();
    let monitor = &screens[0];
    assert!(!monitor.key.is_empty());
    assert!(original[0] > 0 && original[1] > 0 && original != monitor.size);
    let native = monitor.modes.iter().find(|mode| mode.size == monitor.size).copied();
    let key = Some(monitor.key.as_str());
    for cycle in 0..10 {
        let requested = if cycle % 2 == 0 { Shape::Full } else { Shape::Borderless };
        let mode = if cycle == 0 { native } else { None };
        assert_eq!(wear(requested, key, mode).unwrap(), requested);
        settled(requested, monitor.size);
        assert_eq!(wear(Shape::Window, None, None).unwrap(), Shape::Window);
        settled(Shape::Window, original);
    }
    // A previous launch may have saved an output or mode that no longer exists.
    let invalid = Mode { size: [17, 13], hertz: 1 };
    for (screen, mode) in [(Some("unplugged-output"), None), (key, Some(invalid))] {
        assert_eq!(wear(Shape::Full, screen, mode).unwrap(), Shape::Borderless);
        settled(Shape::Borderless, monitor.size);
        assert_eq!(wear(Shape::Window, None, None).unwrap(), Shape::Window);
        settled(Shape::Window, original);
    }
    if std::env::var_os("FORGER_TEST_KEYS").is_some() {
        let press = |key: &str, state: Shape, pixels| {
            while window::next_event().is_some() {}
            assert!(std::process::Command::new("xdotool").args(["key", key]).status().unwrap().success());
            settled(state, pixels);
            let mut notices = Vec::new();
            while let Some(event) = window::next_event() {
                if let window::Event::Fullscreen(full) = event {
                    notices.push(full);
                }
            }
            assert_eq!(notices, [state != Shape::Window]);
        };
        // Coming back by keyboard keeps borderless. An explicit rollback
        // to Window must not reapply a rejected mode on the next F11.
        wear(Shape::Borderless, key, None).unwrap();
        settled(Shape::Borderless, monitor.size);
        press("F11", Shape::Window, original);
        press("alt+Return", Shape::Borderless, monitor.size);
        wear(Shape::Window, None, None).unwrap();
        settled(Shape::Window, original);
        press("F11", Shape::Full, monitor.size);
        press("alt+Return", Shape::Window, original);
        println!("F11 and Alt+Enter, remembered borderless and explicit reset OK");
    }
    window::shut();
    println!(
        "10 display round trips, missing output and invalid mode OK. Original size {original:?}, screen {:?}",
        monitor.size
    );
}

#[cfg(not(target_os = "linux"))]
fn main() {}
