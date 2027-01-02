//! Programs that are installed, see the crate.

#[cfg_attr(target_os = "android", path = "here/store.rs")]
mod fetch;
#[cfg_attr(target_os = "android", path = "here/install.rs")]
mod launch;
mod sign;
mod tag;

use super::{Failure, Status};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

pub use launch::hand_over;

/// The release this program belongs to. Programs that somebody built at home
/// have none and stay as they are.
const OWN: Option<&str> = option_env!("FORGER_TAG");

const INTERVAL: Duration = Duration::from_secs(6 * 3600);

struct Search {
    enabled: bool,
    worker: bool,
    status: Status,
    after: Option<Instant>,
}

impl Search {
    const fn new() -> Self {
        Self { enabled: false, worker: false, status: Status::Idle, after: None }
    }

    fn due(&self, now: Instant) -> bool {
        self.enabled && self.after.is_none_or(|t| now >= t)
    }

    fn request_retry(&mut self) -> bool {
        if !self.enabled || !matches!(self.status, Status::Failed(_)) {
            return false;
        }
        self.after = None;
        self.status = Status::Checking;
        true
    }

    fn finish(&mut self, status: Status, now: Instant) {
        self.status = status;
        self.after = Some(now + INTERVAL);
    }
}

static SEARCH: Mutex<Search> = Mutex::new(Search::new());
static WAKE: Condvar = Condvar::new();

/// Whether this program can become a newer one.
pub fn possible() -> bool {
    // What is loaded is the game, which is no replacement for the server.
    !forger_platform::role::is_server() && OWN.and_then(tag::Tag::read).is_some() && sign::key().is_some()
}

/// The worker waits between checks. No timers run in the rendering loop.
pub fn look() {
    automatic(true);
}

pub fn automatic(enabled: bool) {
    if !possible() {
        return;
    }
    let mut search = SEARCH.lock().unwrap();
    if search.enabled == enabled {
        return;
    }
    search.enabled = enabled;
    search.after = None;
    if enabled && !search.worker && search.status != Status::Ready {
        start(&mut search);
    }
    WAKE.notify_one();
}

fn start(search: &mut Search) {
    search.status = Status::Checking;
    search.worker = std::thread::Builder::new().name("update".into()).spawn(worker).is_ok();
    if !search.worker {
        search.status = Status::Failed(Failure::Start);
    }
}

pub fn retry() {
    let mut search = SEARCH.lock().unwrap();
    if search.request_retry() {
        if search.worker {
            WAKE.notify_one();
        } else {
            start(&mut search);
        }
    }
}

fn worker() {
    let mut search = SEARCH.lock().unwrap();
    while search.enabled && search.status != Status::Ready {
        let now = Instant::now();
        if !search.due(now) {
            let delay = search.after.unwrap() - now;
            search = WAKE.wait_timeout(search, delay).unwrap().0;
            continue;
        }
        search.status = Status::Checking;
        drop(search);
        let result = fetch::newer(|stage| SEARCH.lock().unwrap().status = stage);
        let status = match result {
            Ok(Some(tag)) => {
                forger_platform::say!("version {tag} is ready for the next start");
                Status::Ready
            }
            Ok(None) => Status::Idle,
            Err(why) => {
                forger_platform::say!("update failed: {why:?}");
                Status::Failed(why)
            }
        };
        search = SEARCH.lock().unwrap();
        search.finish(status, Instant::now());
    }
    search.worker = false;
}

pub fn status() -> Status {
    // The player or Android has refused the new version.
    #[cfg(target_os = "android")]
    if launch::refused() {
        SEARCH.lock().unwrap().status = Status::Failed(Failure::Start);
    }
    SEARCH.lock().unwrap().status
}

pub fn ready() -> bool {
    status() == Status::Ready
}

/// False if the game goes on. Android asks the player first and ends the game
/// itself if the answer is yes.
pub fn restart() -> bool {
    #[cfg(target_os = "android")]
    if launch::install() {
        return false;
    }
    if launch::restart() {
        return true;
    }
    SEARCH.lock().unwrap().status = Status::Failed(Failure::Start);
    false
}

#[test]
fn the_next_check_depends_on_completion_and_the_switch() {
    let now = Instant::now();
    let mut s = Search::new();
    assert!(!s.due(now));
    s.enabled = true;
    assert!(s.due(now));
    for status in [Status::Idle, Status::Failed(Failure::Network)] {
        s.finish(status, now);
        assert!(!s.due(now + INTERVAL - Duration::from_secs(1)));
        assert!(s.due(now + INTERVAL));
        s.enabled = false;
        assert!(!s.due(now + INTERVAL));
        s.enabled = true;
    }
}

#[test]
fn retry_wakes_only_one_failed_check() {
    let now = Instant::now();
    let mut s = Search::new();
    s.finish(Status::Failed(Failure::Storage), now);
    assert!(!s.request_retry());
    s.enabled = true;
    assert!(!s.due(now));
    assert!(s.request_retry());
    assert!(s.due(now));
    assert!(!s.request_retry());
    for stage in [Status::Ready, Status::Verifying, Status::Unpacking,
        Status::Downloading { bytes: 42, total: None }] {
        s.status = stage;
        assert!(!s.request_retry());
    }
}
