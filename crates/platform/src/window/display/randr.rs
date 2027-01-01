//! X11 has no per-process mode. Keep a second process waiting on a pipe
//! before changing it, so even an abort closes the pipe and restores it.
//! Wayland never uses this path.
use crate::display::Mode;
use std::process::{Child, Command, Stdio};
use winit::monitor::MonitorHandle;

const RANDR: &str = "/usr/bin/xrandr";

pub(super) fn available() -> bool {
    std::path::Path::new(RANDR).is_file()
}

pub(super) struct Restore(Child);

impl Drop for Restore {
    fn drop(&mut self) {
        self.0.stdin.take();
        if !self.0.wait().is_ok_and(|s| s.success()) {
            crate::say!("could not restore monitor mode");
        }
    }
}

fn rates<'a>(list: &'a str, output: &str, wanted: Option<Mode>) -> Option<(&'a str, &'a str)> {
    let mut selected = false;
    for line in list.lines() {
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else { continue };
        if !line.starts_with(char::is_whitespace) {
            selected = name == output && words.next() == Some("connected");
            continue;
        }
        if !selected {
            continue;
        }
        for item in words {
            let rate = item.trim_end_matches(['*', '+']);
            if let Some(mode) = wanted {
                let dimensions = name.split(['_', '@']).next()?;
                if dimensions != format!("{}x{}", mode.size[0], mode.size[1])
                    || !rate.parse::<f32>().is_ok_and(|r| r.round() as u32 == mode.hertz)
                {
                    continue;
                }
            } else if !item.contains('*') {
                continue;
            }
            return Some((name, rate));
        }
    }
    None
}

fn watch(args: &[&str]) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt;
    // The script is constant. Output names and modes are separate arguments.
    // The watcher should also survive a signal sent to the game's group.
    Command::new("/bin/sh")
        .process_group(0)
        .args(["-c", r#"read -r _ || exec "$@""#, "restore"])
        .args(args)
        .stdin(Stdio::piped())
        .spawn()
}

pub(super) fn change(monitor: &MonitorHandle, mode: Mode) -> Result<Option<Restore>, String> {
    let output = monitor.name().ok_or("unnamed output")?;
    let query = Command::new(RANDR)
        .env("LC_ALL", "C")
        .arg("--query")
        .output()
        .map_err(|e| e.to_string())?;
    let list = String::from_utf8_lossy(&query.stdout);
    let (old, rate) = rates(&list, &output, None).ok_or("output disappeared")?;
    let (size, hz) = rates(&list, &output, Some(mode)).ok_or("unknown video mode")?;
    if (size, hz) == (old, rate) {
        return Ok(None);
    }
    let watcher = watch(&[RANDR, "--output", &output, "--mode", old, "--rate", rate]).map_err(|e| e.to_string())?;
    let restore = Restore(watcher);
    let result = Command::new(RANDR)
        .args(["--output", &output, "--mode", size, "--rate", hz])
        .status()
        .map_err(|e| e.to_string())?;
    if !result.success() {
        return Err("display refused the requested resolution".into());
    }
    Ok(Some(restore))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_output_and_active_rate() {
        let list = "DP-10 connected\n  5120x2880 60.00*+\nDP-1 connected primary\n  2560x1440 120.00+ 59.94*\nHDMI disconnected\n";
        assert_eq!(rates(list, "DP-1", None), Some(("2560x1440", "59.94")));
        assert_eq!(rates(list, "DP-10", None), Some(("5120x2880", "60.00")));
        assert_eq!(rates(list, "HDMI", None), None);
        assert_eq!(rates(list, "DP-2", None), None);
    }

    #[test]
    fn exact_modeline_and_fractional_refresh() {
        let list = "HDMI-1 connected\n  2560x1440_60 59.94+ 50.00*\n";
        let mode = Mode {
            size: [2560, 1440],
            hertz: 60,
        };
        assert_eq!(rates(list, "HDMI-1", Some(mode)), Some(("2560x1440_60", "59.94")));
        assert_eq!(rates(list, "HDMI-1", Some(Mode { hertz: 120, ..mode })), None);
    }

    #[test]
    fn restoration_waits_for_eof_and_keeps_arguments_separate() {
        let mut child = watch(&["/usr/bin/test", "DP 1", "=", "DP 1"]).unwrap();
        assert!(child.try_wait().unwrap().is_none());
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
    }
}
