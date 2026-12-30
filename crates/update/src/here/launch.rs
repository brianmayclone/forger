//! Hands over from the installed game to a newer one.
//!
//! `.forger/program` has these folders and files:
//! - `next`: complete, waits for a start
//! - `current`: what is started, always at the same place, so that firewalls
//!   and the like ask once and not with every version
//! - `tries`: release tag and number of starts without a sign of life
//! - `bad`: the version that did not start and is not tried again
//! - `lock`: held by every game that runs from `current`
//! - `update-lock`: serializes changes to the two program folders
//! - `old` and `next-old`: previous folders during replacement
//! - `work-…`: being loaded

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use super::tag::Tag;

/// The program in a folder of a version.
pub const PROGRAM: &str = if cfg!(windows) {
    "Forger.exe"
} else if cfg!(target_os = "macos") {
    "Forger.app/Contents/MacOS/forger"
} else {
    "forger"
};
/// The file with the name of the version, written last.
const NAME: &str = "VERSION-TAG.txt";
/// Tells the newer game which one has started it.
const FROM: &str = "FORGER_STARTED_BY";
/// Tells the installed game that another one is just closing.
const AGAIN: &str = "FORGER_STARTED_AGAIN";
const TRIES: u32 = 3;
/// After this time a start counts as good.
const ALIVE: Duration = Duration::from_secs(20);

// Antivirus scanners and recently exited games can briefly hold files open.
// Windows ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION.
fn busy(error: &io::Error) -> bool {
    matches!(error.raw_os_error(), Some(5 | 32 | 33))
}

// The lock and all moves in one handover share a single wait budget.
fn retry<T>(waits: &mut u32, mut action: impl FnMut() -> io::Result<T>,
            transient: impl Fn(&io::Error) -> bool) -> io::Result<T> {
    loop {
        match action() {
            Err(error) if *waits > 0 && transient(&error) => {
                *waits -= 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
}

fn move_folder(from: &Path, to: &Path, waits: &mut u32) -> io::Result<()> {
    retry(waits, || fs::rename(from, to), |error| cfg!(windows) && busy(error))
}

fn discard(folder: &Path, waits: &mut u32) -> io::Result<()> {
    retry(waits, || fs::remove_dir_all(folder), |error| cfg!(windows) && busy(error))
}

fn restore(target: &Path, backup: &Path, waits: &mut u32) -> io::Result<()> {
    if !target.try_exists()? && backup.try_exists()? {
        move_folder(backup, target, waits)?;
    }
    Ok(())
}

// Caller holds the update lock and has restored interrupted moves first.
fn replace(source: &Path, target: &Path, backup: &Path, waits: &mut u32) -> io::Result<()> {
    let previous = target.try_exists()?;
    if previous {
        if backup.try_exists()? {
            discard(backup, waits)?;
        }
        move_folder(target, backup, waits)?;
    }
    if let Err(error) = move_folder(source, target, waits) {
        if previous {
            // Even with no waits left we try once. If that fails, the backup
            // stays in place for recovery at the next start.
            restore(target, backup, waits)?;
        }
        return Err(error);
    }
    if previous {
        let _ = discard(backup, waits);
    }
    Ok(())
}

// Do not depend on the last copy of the descriptor closing. Another
// thread can be starting a subprocess while the lock is held.
struct Guard(File);

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

// Keep current stable until spawn or exec has opened the selected program.
struct Selection {
    program: PathBuf,
    _lock: Guard,
}

pub struct Place(pub(super) PathBuf);

impl Place {
    pub fn find() -> Option<Self> {
        Some(Self(forger_platform::paths::own()?.join("program")))
    }

    fn tag(&self, file: &str) -> Option<Tag> {
        Tag::read(&fs::read_to_string(self.0.join(file)).ok()?)
    }

    pub fn waiting(&self) -> Option<Tag> {
        self.tag(&format!("next/{NAME}"))
    }

    fn current(&self) -> Option<Tag> {
        self.tag(&format!("current/{NAME}"))
    }

    pub fn bad(&self) -> Option<Tag> {
        self.tag("bad")
    }

    /// An empty folder to work in. Two games at once have one each.
    pub fn fresh(&self) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.0)?;
        for old in fs::read_dir(&self.0)?.flatten() {
            // Left from a game that ended early, at least a day ago.
            let age = old.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
            if old.file_name().to_string_lossy().starts_with("work-") && age.is_some_and(|a| a.as_secs() > 86400) {
                let _ = fs::remove_dir_all(old.path());
            }
        }
        let work = self.0.join(format!("work-{}", std::process::id()));
        let _ = fs::remove_dir_all(&work);
        fs::create_dir(&work)?;
        Ok(work)
    }

    /// The version in `program` is complete.
    pub fn keep(&self, program: &Path, name: &str) -> io::Result<()> {
        fs::write(program.join(NAME), name)?;
        let mut waits = if cfg!(windows) { 9 } else { 0 };
        let _update = self.update_lock(&mut waits)?;
        let next = self.0.join("next");
        let backup = self.0.join("next-old");
        restore(&next, &backup, &mut waits)?;
        let tag = Tag::read(name).ok_or(io::ErrorKind::InvalidInput)?;
        if self.waiting().is_some_and(|pending| pending >= tag) {
            return Ok(());
        }
        replace(program, &next, &backup, &mut waits)
    }

    fn update_lock(&self, waits: &mut u32) -> io::Result<Guard> {
        let file = File::options().create(true).write(true).truncate(false).open(self.0.join("update-lock"))?;
        retry(waits, || file.try_lock().map_err(io::Error::from),
              |e| e.kind() == io::ErrorKind::WouldBlock)?;
        Ok(Guard(file))
    }

    fn lock(&self) -> io::Result<File> {
        File::options().create(true).write(true).truncate(false).open(self.0.join("lock"))
    }

    /// Makes `next` the current one, if no game runs from there.
    fn advance(&self, own: Tag) -> io::Result<(Guard, Guard)> {
        let again = std::env::var_os(AGAIN).is_some();
        let mut waits = if again { 99 } else if cfg!(windows) { 9 } else { 0 };
        let lock = self.lock()?;
        retry(&mut waits, || lock.try_lock().map_err(io::Error::from),
              |e| again && e.kind() == io::ErrorKind::WouldBlock)?;
        let lock = Guard(lock);
        let update = self.update_lock(&mut waits)?;
        let (current, old) = (self.0.join("current"), self.0.join("old"));
        let next = self.0.join("next");
        restore(&current, &old, &mut waits)?;
        restore(&next, &self.0.join("next-old"), &mut waits)?;
        // A concurrent downloader may have changed the candidate.
        if self.waiting().is_some_and(|tag| tag > own && Some(tag) > self.current() && Some(tag) != self.bad()) {
            replace(&next, &current, &old, &mut waits)?;
            let _ = fs::remove_file(self.0.join("tries"));
        }
        Ok((lock, update))
    }

    fn tries(&self) -> u32 {
        let Ok(text) = fs::read_to_string(self.0.join("tries")) else { return 0 };
        let Some((name, count)) = text.split_once('\n') else { return 0 };
        let Some(tag) = Tag::read(name) else { return 0 };
        if self.current() != Some(tag) { return 0; }
        count.trim().parse().unwrap_or(0)
    }

    fn shared(&self) -> io::Result<Guard> {
        let lock = self.lock()?;
        lock.try_lock_shared()?;
        Ok(Guard(lock))
    }

    /// The newer version to start instead of `own`, if there is one.
    fn choose(&self, own: Tag) -> Option<Selection> {
        let current = self.0.join("current");
        // Even a read-only launch alongside another game needs a lock.
        let (lock, update) = match self.advance(own) {
            Ok((lock, update)) => (lock, Some(update)),
            Err(_) => (self.shared().ok()?, None),
        };
        let name = fs::read_to_string(current.join(NAME)).ok()?;
        let tag = Tag::read(&name)?;
        if tag <= own {
            if update.is_some() {
                let _ = fs::remove_dir_all(&current);
            }
            return None;
        }
        let tries = self.tries();
        if tries >= TRIES {
            if update.is_some() {
                let mut waits = if cfg!(windows) { 9 } else { 0 };
                if move_folder(&current.join(NAME), &self.0.join("bad"), &mut waits).is_ok() {
                    let _ = discard(&current, &mut waits);
                    let _ = fs::remove_file(self.0.join("tries"));
                }
            }
            return None;
        }
        let program = current.join(PROGRAM);
        if !program.is_file() { return None; }
        if update.is_some() {
            fs::write(self.0.join("tries"), format!("{}\n{}", name.trim(), tries + 1)).ok()?;
        }
        Some(Selection { program, _lock: lock })
    }

    // The launcher lock closes at exec or after spawn. Before reading any
    // game assets, check the installed version again under the child's lock.
    fn running(&self, own: Tag) -> Option<Guard> {
        let lock = self.lock().ok()?;
        lock.lock_shared().ok()?;
        let guard = Guard(lock);
        (self.current() == Some(own)).then_some(guard)
    }
}

// A clean short session counts as success. A caught panic before the
// deadline must leave the counter intact, including after this call returns.
fn updated(place: Place, own: Tag, game: impl FnOnce() -> bool) -> bool {
    let Some(lock) = place.running(own) else {
        forger_platform::say!("cannot lock the selected release or its version has changed");
        return false;
    };
    let tries = place.0.join("tries");
    let (done, end) = std::sync::mpsc::channel::<()>();
    let timer = std::thread::Builder::new().name("alive".into()).spawn(move || {
        use std::sync::mpsc::RecvTimeoutError;
        if end.recv_timeout(ALIVE) == Err(RecvTimeoutError::Timeout) {
            let _ = fs::remove_file(tries);
        }
    });
    let good = game();
    drop(done);
    if let Ok(timer) = timer {
        let _ = timer.join();
    }
    if good {
        let _ = fs::remove_file(place.0.join("tries"));
    }
    drop(lock);
    good
}

/// Runs `game`, or a newer version of it if there is one.
pub fn hand_over(game: impl FnOnce() -> bool) -> bool {
    if std::env::var_os(FROM).is_some() {
        let Some((place, own)) = Place::find().zip(super::OWN.and_then(Tag::read)) else {
            return false;
        };
        return updated(place, own, game);
    }
    if super::possible() {
        let own = super::OWN.and_then(Tag::read);
        if let Some(program) = own.and_then(|own| Place::find()?.choose(own)) {
            if start(&program.program) {
                return true;
            }
        }
    }
    game()
}

/// Whether the newer game runs. On Unix it takes the place of this one.
fn start(program: &std::path::Path) -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    let mut newer = Command::new(program);
    newer.args(std::env::args_os().skip(1)).env(FROM, me).env_remove(AGAIN);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Threads end here, also the one that writes the log.
        forger_platform::log::flush();
        let why = newer.exec();
        forger_platform::say!("the newer version does not start: {why}");
        false
    }
    #[cfg(not(unix))]
    {
        newer.spawn().inspect_err(|why| forger_platform::say!("the newer version does not start: {why}")).is_ok()
    }
}

/// Start the installed game once more, which takes the newest version. This
/// one has to end now.
pub fn restart() -> bool {
    let program = std::env::var_os(FROM).map(PathBuf::from).or_else(|| std::env::current_exe().ok());
    program.is_some_and(|p| Command::new(p).env_remove(FROM).env(AGAIN, "1").spawn().is_ok())
}

#[cfg(test)]
mod tests;
