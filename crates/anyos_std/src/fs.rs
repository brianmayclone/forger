//! Files. Paths of anyOS lead to the files that came with the game.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Result, Write};
use std::sync::{Mutex, OnceLock};

use forger_platform::{files, paths::real, secret};

const FAILED: u32 = u32::MAX;

type Open = Mutex<(u32, HashMap<u32, files::File>)>;

fn opened() -> &'static Open {
    static FILES: OnceLock<Open> = OnceLock::new();
    FILES.get_or_init(|| Mutex::new((2, HashMap::new())))
}

/// Opens for reading, other ways are not needed.
pub fn open(path: &str, _flags: u32) -> u32 {
    let (Ok(file), Ok(mut files)) = (files::open(&real(path)), opened().lock()) else { return FAILED };
    files.0 += 1;
    let number = files.0;
    files.1.insert(number, file);
    number
}

pub fn read(file: u32, buf: &mut [u8]) -> u32 {
    let Ok(mut files) = opened().lock() else { return FAILED };
    files.1.get_mut(&file).and_then(|f| f.read(buf).ok()).map_or(FAILED, |n| n as u32)
}

pub fn close(file: u32) -> u32 {
    opened().lock().ok().and_then(|mut f| f.1.remove(&file)).map_or(FAILED, |_| 0)
}

/// Kind (1 is a folder) and size, the rest stays zero.
pub fn stat(path: &str, out: &mut [u32; 7]) -> u32 {
    let Ok((folder, size)) = files::about(&real(path)) else { return FAILED };
    *out = [folder as u32, size.min(u32::MAX as u64) as u32, 0, 0, 0, 0, 0];
    0
}

pub fn mkdir(path: &str) -> u32 {
    std::fs::create_dir(real(path)).map_or(FAILED, |_| 0)
}

/// Deletes a file or an empty folder, as anyOS does. Returns 0 on success.
pub fn unlink(path: &str) -> u32 {
    let path = real(path);
    // Folders of the browser version are only parts of the names of files.
    #[cfg(not(target_family = "wasm"))]
    if std::fs::symlink_metadata(&path).is_ok_and(|about| about.is_dir()) {
        return std::fs::remove_dir(path).map_or(FAILED, |_| 0);
    }
    std::fs::remove_file(path).map_or(FAILED, |_| 0)
}

pub fn read_to_string(path: &str) -> Result<String> {
    String::from_utf8(files::read(&real(path))?).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

pub fn read_to_vec(path: &str) -> Result<Vec<u8>> {
    files::read(&real(path))
}

/// Without rights for others the file is for the own user alone. More is not
/// needed here. Returns 0 on success.
pub fn chmod_unix(path: &str, bits: u16) -> u32 {
    if bits & 0o077 != 0 {
        return FAILED;
    }
    secret::keep_private(&real(path)).map_or(FAILED, |_| 0)
}

/// The old content stays until the new one is complete. Who may read the file
/// stays as it was.
pub fn write_bytes(path: &str, data: &[u8]) -> Result<()> {
    let path = real(path);
    let mut name = path.clone().into_os_string();
    name.push(".new");
    let written = File::create(&name).and_then(|mut file| {
        secret::protect_like(&path, name.as_ref())?;
        file.write_all(data)?;
        // This may take a second on a busy disk. An empty file has nothing
        // that could get lost.
        if data.is_empty() { Ok(()) } else { file.sync_all() }
    });
    let done = written.and_then(|_| std::fs::rename(&name, &path));
    if let Err(e) = &done {
        crate::println!("forger: could not write {}: {}", path.display(), e);
        let _ = std::fs::remove_file(&name);
    }
    done
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_folder_is_deleted_only_when_empty() {
        let folder = std::env::temp_dir().join(format!("forger-unlink-{}", std::process::id()));
        let folder = folder.to_str().unwrap();
        let file = format!("{folder}/world.json");
        assert_eq!(super::mkdir(folder), 0);
        super::write_bytes(&file, b"{}").unwrap();
        assert_ne!(super::unlink(folder), 0);
        assert_eq!((super::unlink(&file), super::unlink(folder)), (0, 0));
        assert_ne!(super::unlink(&file), 0);
        assert!(!std::path::Path::new(folder).exists());
    }

    #[test]
    fn a_secret_stays_one() {
        let path = std::env::temp_dir().join(format!("forger-secret-{}", std::process::id()));
        let name = path.to_str().unwrap();
        let rights = || std::fs::metadata(name).unwrap().permissions().mode() & 0o777;
        super::write_bytes(name, b"").unwrap();
        assert_eq!(super::chmod_unix(name, 0o600), 0);
        super::write_bytes(name, b"key").unwrap();
        assert_eq!((rights(), super::read_to_vec(name).unwrap()), (0o600, b"key".to_vec()));
        std::fs::remove_file(name).unwrap();
        // Also if another program did it, or this one the last time.
        let name = &format!("{name}-other");
        let rights = || std::fs::metadata(name).unwrap().permissions().mode() & 0o777;
        super::write_bytes(name, b"").unwrap();
        std::fs::set_permissions(name, std::fs::Permissions::from_mode(0o640)).unwrap();
        super::write_bytes(name, b"new").unwrap();
        assert_eq!(rights(), 0o640);
        std::fs::remove_file(name).unwrap();
    }
}
