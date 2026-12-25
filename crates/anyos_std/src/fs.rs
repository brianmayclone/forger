//! Files. Paths of anyOS lead to the files that came with the game.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Result, Write};
use std::sync::{Mutex, OnceLock};

use forger_platform::paths::real;

const FAILED: u32 = u32::MAX;

fn files() -> &'static Mutex<(u32, HashMap<u32, File>)> {
    static FILES: OnceLock<Mutex<(u32, HashMap<u32, File>)>> = OnceLock::new();
    FILES.get_or_init(|| Mutex::new((2, HashMap::new())))
}

/// Opens for reading, other ways are not needed.
pub fn open(path: &str, _flags: u32) -> u32 {
    let (Ok(file), Ok(mut files)) = (File::open(real(path)), files().lock()) else { return FAILED };
    files.0 += 1;
    let number = files.0;
    files.1.insert(number, file);
    number
}

pub fn read(file: u32, buf: &mut [u8]) -> u32 {
    let Ok(mut files) = files().lock() else { return FAILED };
    files.1.get_mut(&file).and_then(|f| f.read(buf).ok()).map_or(FAILED, |n| n as u32)
}

pub fn close(file: u32) -> u32 {
    files().lock().ok().and_then(|mut f| f.1.remove(&file)).map_or(FAILED, |_| 0)
}

/// Kind (1 is a folder) and size, the rest stays zero.
pub fn stat(path: &str, out: &mut [u32; 7]) -> u32 {
    let Ok(about) = std::fs::metadata(real(path)) else { return FAILED };
    *out = [about.is_dir() as u32, about.len().min(u32::MAX as u64) as u32, 0, 0, 0, 0, 0];
    0
}

pub fn mkdir(path: &str) -> u32 {
    std::fs::create_dir(real(path)).map_or(FAILED, |_| 0)
}

pub fn read_to_string(path: &str) -> Result<String> {
    std::fs::read_to_string(real(path))
}

pub fn read_to_vec(path: &str) -> Result<Vec<u8>> {
    std::fs::read(real(path))
}

/// The old content stays until the new one is complete.
pub fn write_bytes(path: &str, data: &[u8]) -> Result<()> {
    let path = real(path);
    let mut name = path.clone().into_os_string();
    name.push(".new");
    let written = File::create(&name).and_then(|mut file| {
        file.write_all(data)?;
        file.sync_all()
    });
    let done = written.and_then(|_| std::fs::rename(&name, &path));
    if let Err(e) = &done {
        crate::println!("forger: could not write {}: {}", path.display(), e);
        let _ = std::fs::remove_file(&name);
    }
    done
}
