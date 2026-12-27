use std::process::Child;
use std::sync::Mutex;
use std::thread::JoinHandle;
use std::time::Duration;

pub const ARGS_MAX: usize = 4096;

/// Everything after the name of the program.
pub fn args(buf: &mut [u8]) -> &str {
    let mut all = forger_platform::role::arguments().join(" ");
    while all.len() > buf.len() {
        all.pop();
    }
    buf[..all.len()].copy_from_slice(all.as_bytes());
    std::str::from_utf8(&buf[..all.len()]).unwrap_or("")
}

/// Ends the program at once.
pub fn exit(code: u32) -> ! {
    forger_platform::log::flush();
    std::process::exit(code as i32)
}

pub fn sleep(ms: u32) {
    std::thread::sleep(Duration::from_millis(ms as u64));
}

/// Whether somebody wants this program to save and end.
pub fn stop_requested() -> bool {
    forger_platform::stop::wished()
}

pub fn yield_cpu() {
    std::thread::yield_now();
}

/// Starts this game once more, it knows no other program.
pub fn spawn_here(_path: &str, args: &str) -> u32 {
    let start = std::env::current_exe().and_then(|p| std::process::Command::new(p).args(args.split_whitespace().skip(1)).spawn());
    start.map_or(u32::MAX, |child| {
        let id = child.id();
        if let Ok(mut all) = CHILDREN.lock() {
            all.push(child);
        }
        id
    })
}

static CHILDREN: Mutex<Vec<Child>> = Mutex::new(Vec::new());

/// Ends a program from `spawn_here` at once. Others are none of our business.
pub fn kill(id: u32) -> u32 {
    let Ok(mut all) = CHILDREN.lock() else { return u32::MAX };
    let Some(at) = all.iter().position(|child| child.id() == id) else { return u32::MAX };
    let mut child = all.swap_remove(at);
    child.kill().and_then(|_| child.wait()).map_or(u32::MAX, |_| 0)
}

/// A thread that goes on when this is dropped.
pub struct Thread(Option<JoinHandle<()>>);

impl Thread {
    pub fn spawn_with_stack(entry: fn(), stack: usize, name: &str) -> std::io::Result<Thread> {
        // Systems and debug builds need more room than anyOS.
        let builder = std::thread::Builder::new().name(name.into()).stack_size(stack.max(2 << 20));
        builder.spawn(entry).map(|t| Thread(Some(t)))
    }

    /// The result once the thread has ended.
    pub fn try_join(&mut self) -> Option<u32> {
        match &self.0 {
            Some(thread) if !thread.is_finished() => None,
            _ => Some(self.0.take().map_or(0, |t| t.join().is_err() as u32)),
        }
    }
}
