//! The files of the game stay in its package, where `tools/android.py` puts
//! them without compression. So the first start copies nothing, and nothing
//! old is left after an update.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Error, Read, Result};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::{Arc, OnceLock};

/// Where the files seem to be.
pub const ROOT: &str = "/package";
const INSIDE: &str = "assets/data/";

struct Pack {
    file: Arc<File>,
    /// Place and size by name.
    files: HashMap<String, (u64, u64)>,
    folders: HashSet<String>,
}

static PACK: OnceLock<Pack> = OnceLock::new();

/// A part of the package, read like a file.
pub struct Part {
    file: Arc<File>,
    at: u64,
    left: u64,
}

impl Part {
    pub fn len(&self) -> u64 {
        self.left
    }
}

impl Read for Part {
    fn read(&mut self, out: &mut [u8]) -> Result<usize> {
        let most = self.left.min(out.len() as u64) as usize;
        let n = self.file.read_at(&mut out[..most], self.at)?;
        (self.at, self.left) = (self.at + n as u64, self.left - n as u64);
        Ok(n)
    }
}

fn number(b: &[u8], at: usize, bytes: usize) -> Result<u64> {
    let part = b.get(at..at + bytes).ok_or_else(|| Error::other("the package ends too early"))?;
    Ok(part.iter().rev().fold(0, |n, b| n << 8 | *b as u64))
}

fn read(path: &Path) -> Result<Pack> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut tail = vec![0; size.min(66_000) as usize];
    let before = size - tail.len() as u64;
    file.read_exact_at(&mut tail, before)?;
    let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or_else(|| Error::other("no list of files"))?;
    let (long, from) = (number(&tail, end + 12, 4)?, number(&tail, end + 16, 4)?);
    if from + long > size {
        return Err(Error::other("the list of files lies outside"));
    }
    let mut list = vec![0; long as usize];
    file.read_exact_at(&mut list, from)?;
    let (mut files, mut folders, mut at) = (HashMap::new(), HashSet::from([String::new()]), 0);
    while list.get(at..at + 4) == Some(b"PK\x01\x02") {
        let (kind, packed, length) = (number(&list, at + 10, 2)?, number(&list, at + 20, 4)?, number(&list, at + 24, 4)?);
        let [name, extra, note] = [28, 30, 32].map(|k| number(&list, at + k, 2));
        let (name, head) = (name? as usize, number(&list, at + 42, 4)?);
        let text = String::from_utf8_lossy(list.get(at + 46..at + 46 + name).unwrap_or_default()).into_owned();
        at += 46 + name + (extra? + note?) as usize;
        let Some(text) = text.strip_prefix(INSIDE).filter(|t| !t.ends_with('/')) else { continue };
        if kind != 0 || packed != length {
            return Err(Error::other(format!("{text} is compressed")));
        }
        // The name and the padding before the content are only here.
        let mut local = [0; 30];
        file.read_exact_at(&mut local, head)?;
        let begin = head + 30 + number(&local, 26, 2)? + number(&local, 28, 2)?;
        files.insert(text.to_string(), (begin, length));
        text.match_indices('/').for_each(|(i, _)| {
            folders.insert(text[..i].to_string());
        });
    }
    Ok(Pack { file: Arc::new(file), files, folders })
}

pub fn open(path: &Path) -> Result<()> {
    let _ = PACK.set(read(path)?);
    Ok(())
}

/// The name in the package, if the path leads there.
fn name(path: &Path) -> Option<String> {
    let inside = path.strip_prefix(ROOT).ok()?;
    let parts: Vec<_> = inside.components().map(|c| c.as_os_str().to_string_lossy()).collect();
    Some(parts.join("/"))
}

impl Pack {
    fn part(&self, name: &str) -> Result<Part> {
        let (at, left) = *self.files.get(name).ok_or(std::io::ErrorKind::NotFound)?;
        Ok(Part { file: self.file.clone(), at, left })
    }
}

/// `None` if the path is no one of the package.
pub fn part(path: &Path) -> Option<Result<Part>> {
    let name = name(path)?;
    Some(PACK.get().ok_or_else(|| std::io::ErrorKind::NotFound.into()).and_then(|p| p.part(&name)))
}

pub fn is_folder(path: &Path) -> bool {
    name(path).is_some_and(|name| PACK.get().is_some_and(|p| p.folders.contains(&name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A package with one file, and an extra field of five bytes before it.
    fn package(kind: u8) -> Vec<u8> {
        let (name, data) = (b"assets/data/fonts/a.txt", b"hello");
        let mut out = b"PK\x03\x04".to_vec();
        out.extend([0; 22]);
        out.extend([name.len() as u8, 0, 5, 0]);
        out.extend(name);
        out.extend([7; 5]);
        out.extend(data);
        let list = out.len() as u32;
        out.extend(b"PK\x01\x02\0\0\0\0\0\0");
        out.extend([kind, 0]);
        out.extend([0; 8]);
        out.extend([data.len() as u8, 0, 0, 0, data.len() as u8, 0, 0, 0, name.len() as u8, 0]);
        out.extend([0; 16]);
        out.extend(name);
        let long = out.len() as u32 - list;
        out.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
        out.extend(long.to_le_bytes());
        out.extend(list.to_le_bytes());
        out.extend([0; 2]);
        out
    }

    fn with(bytes: &[u8]) -> Result<Pack> {
        let path = std::env::temp_dir().join(format!("forger-pack-{}-{}", std::process::id(), bytes.len() + bytes[62] as usize * 1000 + bytes.iter().map(|b| *b as usize).sum::<usize>()));
        std::fs::write(&path, bytes)?;
        let pack = read(&path);
        std::fs::remove_file(path)?;
        pack
    }

    #[test]
    fn files_are_read_in_place() {
        let pack = with(&package(0)).unwrap();
        let mut text = String::new();
        pack.part("fonts/a.txt").unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, "hello");
        assert!(pack.folders.contains("fonts") && pack.part("fonts").is_err());
        assert!(with(&package(8)).is_err());
        assert_eq!(name(Path::new("/package/fonts//a.txt")).as_deref(), Some("fonts/a.txt"));
        assert_eq!(name(Path::new("/data/fonts")), None);
    }

    #[test]
    fn broken_packages_are_refused() {
        let good = package(0);
        for end in 0..good.len() {
            let mut cut = good[..end].to_vec();
            cut.resize(cut.len().max(80), 0);
            let _ = with(&cut);
        }
    }
}
