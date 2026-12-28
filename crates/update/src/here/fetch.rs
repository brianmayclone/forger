//! Loads a newer version. The network is left to curl, which comes with
//! Windows and macOS and almost every Linux and knows the certificates and
//! the ways of the system.

use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Stdio};

use sha2::{Digest, Sha256};

use super::launch::{self, Place};
use super::sign::{self, List};
use super::tag::Tag;

const HOME: &str = "https://github.com/brianmayclone/forger/releases";

fn curl(arguments: &[&str], url: &str, to: Option<&Path>, seconds: u32) -> Result<Vec<u8>, String> {
    // Not whatever lies in the folder of the game.
    let mut program = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").ok_or("no SystemRoot")?;
        Command::new(Path::new(&root).join("System32").join("curl.exe"))
    } else if cfg!(target_os = "macos") {
        Command::new("/usr/bin/curl")
    } else {
        Command::new("curl")
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        program.creation_flags(NO_WINDOW);
    }
    // The first argument: no file with settings of the user.
    program.args(["-q", "-sSf", "-A", "Forger", "--connect-timeout", "15", "--max-time"]).arg(seconds.to_string());
    if url.starts_with("https:") {
        program.args(["--proto", "=https"]);
    }
    program.args(arguments);
    if let Some(to) = to {
        program.arg("-o").arg(to);
    }
    let done = program.arg(url).stdin(Stdio::null()).output().map_err(|e| format!("curl: {e}"))?;
    if !done.status.success() {
        return Err(String::from_utf8_lossy(&done.stderr).trim().to_string());
    }
    Ok(done.stdout)
}

fn sum(file: &Path) -> std::io::Result<[u8; 32]> {
    let mut hash = Sha256::new();
    std::io::copy(&mut File::open(file)?, &mut hash)?;
    Ok(hash.finalize().into())
}

/// Unpacks without the folder around everything.
fn unpack(file: &Path, to: &Path) -> std::io::Result<()> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(File::open(file)?));
    archive.set_preserve_mtime(false);
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let inside: std::path::PathBuf = path.components().skip(1).collect();
        let plain = inside.components().all(|c| matches!(c, std::path::Component::Normal(_)));
        if inside.as_os_str().is_empty() {
            continue;
        }
        if !plain || !(entry.header().entry_type().is_file() || entry.header().entry_type().is_dir()) {
            return Err(std::io::Error::other("something in the archive does not belong there"));
        }
        let goal = to.join(inside);
        if let Some(folder) = goal.parent() {
            fs::create_dir_all(folder)?;
        }
        entry.unpack(goal)?;
    }
    Ok(())
}

/// The name of a newer version that now waits for the next start.
pub fn newer() -> Result<Option<String>, String> {
    let why = |what: &'static str| move |e: std::io::Error| format!("{what}: {e}");
    let own = super::OWN.and_then(Tag::read).ok_or("no version")?;
    let key = sign::key().ok_or("no key")?;
    // For tests: another place, with the same key.
    let home = std::env::var("FORGER_UPDATES").unwrap_or_else(|_| HOME.into());
    let place = Place::find().ok_or("no folder")?;

    // The page of the newest release leads to the one with its name.
    let sink = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let page = curl(&["-I", "-w", "%{redirect_url}"], &format!("{home}/latest"), Some(Path::new(sink)), 30)?;
    let page = String::from_utf8_lossy(&page).trim().to_string();
    let name = page.rsplit('/').next().unwrap_or_default();
    let tag = Tag::read(name).ok_or("the newest release has no name")?;
    if tag <= own || place.bad() == Some(tag) {
        return Ok(None);
    }
    if place.waiting() == Some(tag) {
        return Ok(Some(name.into()));
    }

    let load = |file: &str| curl(&["-L", "--max-filesize", "65536"], &format!("{home}/download/{name}/{file}"), None, 60);
    let list = List::read(&key, &load("update.txt")?, &load("update.sig")?, name)?;
    let (archive, wanted) = list.archive().ok_or("there is nothing for this system")?;
    let work = place.fresh().map_err(why("folder"))?;
    let file = work.join("archive");
    curl(&["-L", "--max-filesize", "500000000"], &format!("{home}/download/{name}/{archive}"), Some(&file), 3600)?;
    if &sum(&file).map_err(why("archive"))? != wanted {
        let _ = fs::remove_dir_all(&work);
        return Err("the archive is not the signed one".into());
    }
    let program = work.join("program");
    unpack(&file, &program).map_err(why("archive"))?;
    if !program.join(launch::PROGRAM).is_file() {
        return Err("there is no program in the archive".into());
    }
    place.keep(&program, name).map_err(why("folder"))?;
    let _ = fs::remove_dir_all(&work);
    Ok(Some(name.into()))
}
