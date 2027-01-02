//! Files of the game and of the user. On Android those of the game are parts of
//! its package, elsewhere all are plain files.

use std::io::{Read, Result};
use std::path::Path;

pub type File = Box<dyn Read + Send>;

pub fn open(path: &Path) -> Result<File> {
    #[cfg(target_os = "android")]
    if let Some(part) = crate::android::pack::part(path) {
        return Ok(Box::new(part?));
    }
    Ok(Box::new(std::fs::File::open(path)?))
}

pub fn read(path: &Path) -> Result<Vec<u8>> {
    #[cfg(target_os = "android")]
    if let Some(part) = crate::android::pack::part(path) {
        let mut part = part?;
        let mut all = Vec::with_capacity(part.len() as usize);
        part.read_to_end(&mut all)?;
        return Ok(all);
    }
    std::fs::read(path)
}

/// Whether it is a folder, and its size.
pub fn about(path: &Path) -> Result<(bool, u64)> {
    #[cfg(target_os = "android")]
    if let Some(part) = crate::android::pack::part(path) {
        return if crate::android::pack::is_folder(path) { Ok((true, 0)) } else { Ok((false, part?.len())) };
    }
    let about = std::fs::metadata(path)?;
    Ok((about.is_dir(), about.len()))
}
