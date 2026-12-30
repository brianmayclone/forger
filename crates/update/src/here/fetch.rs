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
use super::{Failure, Status};

const HOME: &str = "https://github.com/brianmayclone/forger/releases";

fn request(arguments: &[&str], url: &str, seconds: u32) -> Result<Command, Failure> {
    // Not whatever lies in the folder of the game.
    let mut program = if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").ok_or(Failure::Unavailable)?;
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
    #[cfg(test)]
    if url.starts_with("http://127.0.0.1:") {
        program.args(["--noproxy", "*"]);
    }
    program.args(arguments);
    program.arg(url).stdin(Stdio::null());
    Ok(program)
}

fn curl(arguments: &[&str], url: &str, seconds: u32) -> Result<Vec<u8>, Failure> {
    let done = request(arguments, url, seconds)?.output().map_err(|_| Failure::Unavailable)?;
    if !done.status.success() {
        return Err(Failure::Network);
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
pub fn newer(mut report: impl FnMut(Status)) -> Result<Option<String>, Failure> {
    let own = super::OWN.and_then(Tag::read).ok_or(Failure::Unavailable)?;
    let key = sign::key().ok_or(Failure::Unavailable)?;
    let home = std::env::var("FORGER_UPDATES").unwrap_or_else(|_| HOME.into());
    let place = Place::find().ok_or(Failure::Storage)?;
    check(&home, &place, own, &key, &mut report)
}

fn check(home: &str, place: &Place, own: Tag, key: &ed25519_compact::PublicKey,
         report: &mut impl FnMut(Status)) -> Result<Option<String>, Failure> {
    let sink = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let page = curl(&["-I", "-o", sink, "-w", "%{redirect_url}"], &format!("{home}/latest"), 30)?;
    let page = String::from_utf8_lossy(&page);
    let name = page.trim().rsplit('/').next().unwrap_or_default();
    let tag = Tag::read(name).ok_or(Failure::Unavailable)?;
    if tag <= own {
        return Ok(None);
    }
    if place.bad() == Some(tag) {
        return Err(Failure::Start);
    }
    if place.waiting() == Some(tag) {
        return Ok(Some(name.into()));
    }

    let load = |file: &str| curl(&["-L", "--max-filesize", "65536"], &format!("{home}/download/{name}/{file}"), 60);
    let list = List::read(key, &load("update.txt")?, &load("update.sig")?, name).map_err(|_| Failure::Verify)?;
    let (archive, wanted) = list.archive().ok_or(Failure::Unavailable)?;
    let work = place.fresh().map_err(|_| Failure::Storage)?;
    let result = (|| {
        let file = work.join("archive");
        download(&format!("{home}/download/{name}/{archive}"), &file, report)?;
        report(Status::Verifying);
        if &sum(&file).map_err(|_| Failure::Storage)? != wanted {
            return Err(Failure::Verify);
        }
        report(Status::Unpacking);
        let program = work.join("program");
        unpack(&file, &program).map_err(|e| match e.kind() {
            std::io::ErrorKind::InvalidData | std::io::ErrorKind::UnexpectedEof => Failure::Verify,
            _ => Failure::Storage,
        })?;
        if !program.join(launch::PROGRAM).is_file() {
            return Err(Failure::Verify);
        }
        place.keep(&program, name).map_err(|e| match e.kind() {
            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::PermissionDenied => Failure::Busy,
            _ if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) => Failure::Busy,
            _ => Failure::Storage,
        })?;
        Ok(Some(name.into()))
    })();
    let _ = fs::remove_dir_all(&work);
    result
}

// Only the final response describes the archive. Redirects have their own sizes.
fn length(headers: &str) -> Option<u64> {
    let final_response = headers.rsplit("HTTP/").next()?;
    let mut lines = final_response.lines();
    if lines.next()?.split_whitespace().nth(1)? != "200" {
        return None;
    }
    lines.find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case("content-length").then(|| value.trim().parse().ok()).flatten()
    }).filter(|&n| n > 0)
}

fn download(url: &str, file: &Path, report: &mut impl FnMut(Status)) -> Result<(), Failure> {
    use std::io::{Read, Write};
    const LIMIT: u64 = 500_000_000;
    let headers = file.with_extension("headers");
    let mut output = File::create(file).map_err(|_| Failure::Storage)?;
    report(Status::Downloading { bytes: 0, total: None });
    let mut child = request(&["-L", "--max-filesize", &LIMIT.to_string()], url, 3600)?
        .arg("-D").arg(&headers).stdout(Stdio::piped()).stderr(Stdio::null())
        .spawn().map_err(|_| Failure::Unavailable)?;
    let mut body = child.stdout.take().unwrap();
    let result = (|| {
        let mut buf = [0; 65536];
        let mut bytes = 0;
        let mut total = None;
        loop {
            let count = body.read(&mut buf).map_err(|_| Failure::Network)?;
            if count == 0 {
                break;
            }
            if bytes == 0 {
                total = fs::read_to_string(&headers).ok().and_then(|h| length(&h));
                let _ = fs::remove_file(&headers);
            }
            bytes += count as u64;
            if bytes > LIMIT {
                return Err(Failure::Unavailable);
            }
            output.write_all(&buf[..count]).map_err(|_| Failure::Storage)?;
            report(Status::Downloading { bytes, total });
        }
        Ok(())
    })();
    drop(body);
    if result.is_err() {
        let _ = child.kill();
    }
    let done = child.wait();
    result?;
    if !done.is_ok_and(|s| s.success()) {
        return Err(Failure::Network);
    }
    Ok(())
}

#[test]
fn redirect_lengths_are_not_progress() {
    let first = "HTTP/1.1 302 Found\r\nContent-Length: 17\r\n\r\n";
    assert_eq!(length(first), None);
    assert_eq!(length(&format!("{first}HTTP/2 200\r\ncontent-length: 8123\r\n")), Some(8123));
    assert_eq!(length(&format!("{first}HTTP/2 200\r\nTransfer-Encoding: chunked\r\n")), None);
}

#[cfg(test)]
mod tests;
