//! Loads a newer package on Android, which brings its own network. Only the
//! signature and the sum of it are for us to check, whether it comes from the
//! same maker is checked once more by Android.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use forger_platform::android::java;
use sha2::{Digest, Sha256};

use super::sign::{self, List};
use super::tag::Tag;
use super::{Failure, Status};

const HOME: &str = "https://github.com/brianmayclone/forger/releases";
const LIMIT: u64 = 500_000_000;
/// The phone has left the Wi-Fi.
const WAITS: i64 = -5;

pub fn folder() -> Option<PathBuf> {
    Some(forger_platform::paths::own()?.join("update"))
}

fn sum(file: &Path) -> std::io::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    std::io::copy(&mut File::open(file)?, &mut hash)?;
    Ok(hash.finalize().into())
}

fn load(url: &str, file: &Path, most: u64) -> Result<bool, Failure> {
    outcome(java::fetch(url, file.to_str().ok_or(Failure::Storage)?, most))
}

fn offer(name: &str, ready: &Path) {
    if let Some(file) = ready.to_str() {
        java::offer(name, file);
    }
}

/// False if there is no such file.
fn outcome(size: i64) -> Result<bool, Failure> {
    match size {
        -404 => Ok(false),
        -3 => Err(Failure::Unavailable),
        -2 => Err(Failure::Storage),
        n if n < 0 => Err(Failure::Network),
        _ => Ok(true),
    }
}

/// The name of a newer version that waits for the player.
pub fn newer(mut report: impl FnMut(Status) + Send) -> Result<Option<String>, Failure> {
    let own = super::OWN.and_then(Tag::read).ok_or(Failure::Unavailable)?;
    let key = sign::key().ok_or(Failure::Unavailable)?;
    let home = std::env::var("FORGER_UPDATES").unwrap_or_else(|_| HOME.into());
    let folder = folder().ok_or(Failure::Storage)?;
    let page = java::redirect(&format!("{home}/latest")).filter(|p| !p.is_empty()).ok_or(Failure::Network)?;
    let name = page.rsplit('/').next().unwrap_or_default();
    let tag = Tag::read(name).ok_or(Failure::Unavailable)?;
    if tag <= own {
        // This may be the version that was loaded the last time.
        let _ = fs::remove_dir_all(&folder);
        return Ok(None);
    }
    fs::create_dir_all(&folder).map_err(|_| Failure::Storage)?;
    let small = |file: &str| -> Result<Option<Vec<u8>>, Failure> {
        let to = folder.join(file);
        let there = load(&format!("{home}/download/{name}/{file}"), &to, 65_536)?;
        there.then(|| fs::read(&to).map_err(|_| Failure::Storage)).transpose()
    };
    // A release without them has nothing for Android yet.
    let Some(text) = small("update-android.txt")? else { return Ok(None) };
    let signature = small("update-android.sig")?.ok_or(Failure::Verify)?;
    let list = List::read(&key, &text, &signature, name).map_err(|_| Failure::Verify)?;
    let (package, wanted) = list.archive().ok_or(Failure::Unavailable)?;
    let ready = folder.join(super::launch::PACKAGE);
    if sum(&ready).is_ok_and(|s| &s == wanted) {
        offer(name, &ready);
        return Ok(Some(name.into()));
    }
    let part = folder.join("part");
    java::LOADED.iter().for_each(|n| n.store(0, Relaxed));
    let url = format!("{home}/download/{name}/{package}");
    // What an earlier try of the same version has left is kept.
    let of = folder.join("part-of");
    if fs::read_to_string(&of).ok().as_deref() != Some(name) {
        let _ = fs::remove_file(&part);
        fs::write(&of, name).map_err(|_| Failure::Storage)?;
    }
    let loaded = loop {
        java::wait_for_network(name, &url);
        let result = std::thread::scope(|s| {
            let work = s.spawn(|| java::fetch(&url, part.to_str()?, LIMIT).into());
            while !work.is_finished() {
                let [bytes, total] = [0, 1].map(|i| java::LOADED[i].load(Relaxed).max(0) as u64);
                report(Status::Downloading { bytes, total: (total > 0).then_some(total) });
                std::thread::sleep(Duration::from_millis(200));
            }
            work.join().ok().flatten()
        });
        if result != Some(WAITS) {
            break outcome(result.unwrap_or(-1))?;
        }
    };
    if !loaded {
        return Err(Failure::Unavailable);
    }
    report(Status::Verifying);
    if &sum(&part).map_err(|_| Failure::Storage)? != wanted {
        let _ = fs::remove_file(&part);
        return Err(Failure::Verify);
    }
    fs::rename(&part, &ready).map_err(|_| Failure::Storage)?;
    offer(name, &ready);
    Ok(Some(name.into()))
}
