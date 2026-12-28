//! Hands over from the installed game to a newer one.
//!
//! `.forger/program` has these folders and files:
//! - `next`: complete, waits for a start
//! - `current`: what is started, always at the same place, so that firewalls
//!   and the like ask once and not with every version
//! - `tries`: how often it was started without a sign of life
//! - `bad`: the version that did not start and is not tried again
//! - `lock`: held by every game that runs from `current`
//! - `work-…`: being loaded

use std::fs::{self, File};
use std::io;
use std::path::PathBuf;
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

pub struct Place(PathBuf);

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
    pub fn keep(&self, program: &std::path::Path, name: &str) -> io::Result<()> {
        fs::write(program.join(NAME), name)?;
        let next = self.0.join("next");
        if next.exists() {
            fs::remove_dir_all(&next)?;
        }
        fs::rename(program, next)
    }

    fn lock(&self) -> io::Result<File> {
        File::options().create(true).write(true).truncate(false).open(self.0.join("lock"))
    }

    /// Makes `next` the current one, if no game runs from there.
    fn advance(&self) -> io::Result<()> {
        let lock = self.lock()?;
        lock.try_lock().map_err(io::Error::from)?;
        let (current, old) = (self.0.join("current"), self.0.join("old"));
        let _ = fs::remove_dir_all(&old);
        if current.exists() {
            fs::rename(&current, &old)?;
        }
        fs::rename(self.0.join("next"), current)?;
        let _ = fs::remove_file(self.0.join("tries"));
        let _ = fs::remove_dir_all(old);
        Ok(())
    }

    fn tries(&self) -> u32 {
        fs::read_to_string(self.0.join("tries")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
    }

    /// The newer version to start instead of `own`, if there is one.
    fn choose(&self, own: Tag) -> Option<PathBuf> {
        let current = self.0.join("current");
        if self.waiting().is_some_and(|next| next > own && Some(next) > self.current() && Some(next) != self.bad()) {
            // The game that asked for this start may need a moment to close.
            let patience = if std::env::var_os(AGAIN).is_some() { 100 } else { 1 };
            for _ in 0..patience {
                if self.advance().is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        let tag = self.current()?;
        if tag <= own {
            // Somebody has installed a newer one by hand.
            let _ = fs::remove_dir_all(&current);
            return None;
        }
        let tries = self.tries();
        if tries >= TRIES {
            let _ = fs::rename(current.join(NAME), self.0.join("bad"));
            let _ = fs::remove_dir_all(&current);
            let _ = fs::remove_file(self.0.join("tries"));
            return None;
        }
        let program = current.join(PROGRAM);
        program.is_file().then(|| {
            let _ = fs::write(self.0.join("tries"), (tries + 1).to_string());
            program
        })
    }
}

/// This start was good.
fn alive() {
    if let Some(place) = Place::find() {
        let _ = fs::remove_file(place.0.join("tries"));
    }
}

/// Runs `game`, or a newer version of it if there is one.
pub fn hand_over(game: impl FnOnce()) {
    if std::env::var_os(FROM).is_some() {
        // Held until this game ends.
        let _lock = Place::find().and_then(|p| p.lock().ok()).inspect(|l| {
            let _ = l.lock_shared();
        });
        let _ = std::thread::Builder::new().name("alive".into()).spawn(|| {
            std::thread::sleep(ALIVE);
            alive();
        });
        game();
        return alive();
    }
    if super::possible() {
        let own = super::OWN.and_then(Tag::read);
        if let Some(program) = own.and_then(|own| Place::find()?.choose(own)) {
            if start(&program) {
                return;
            }
        }
    }
    game();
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
