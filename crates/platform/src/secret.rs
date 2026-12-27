//! Keys and passwords: random numbers nobody can guess, and files nobody else
//! can read.

use std::collections::HashSet;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Random numbers of the system. If it has none there is no replacement.
pub fn random(out: &mut [u8]) -> bool {
    !out.is_empty() && getrandom::fill(out).is_ok()
}

fn known() -> &'static Mutex<HashSet<PathBuf>> {
    static KNOWN: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    KNOWN.get_or_init(Default::default)
}

/// From now on only the user who runs this, and who manages the computer, may
/// read the file. That stays so if `files` in `anyos_std` replaces it.
pub fn keep_private(path: &Path) -> Result<()> {
    close(path)?;
    known().lock().map_err(|_| Error::other("lock"))?.insert(path.into());
    Ok(())
}

/// Gives the empty file `new` the protection of `old`, whose place it takes.
pub fn protect_like(old: &Path, new: &Path) -> Result<()> {
    if known().lock().map_err(|_| Error::other("lock"))?.contains(old) {
        return close(new);
    }
    #[cfg(unix)]
    if let Ok(about) = std::fs::metadata(old) {
        std::fs::set_permissions(new, about.permissions())?;
    }
    Ok(())
}

#[cfg(unix)]
fn close(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
}

/// The owner, the system and administrators may do everything, others nothing,
/// whatever the folder says.
#[cfg(windows)]
fn close(path: &Path) -> Result<()> {
    if crate::role::is_service() {
        // The folder of the service is closed already. An administrator who
        // gives an order must not lock the service out of the file.
        return Ok(());
    }
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
    use windows_sys::Win32::Security::{SetFileSecurityW, DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION};

    let rules: Vec<u16> = "D:P(A;;FA;;;OW)(A;;FA;;;SY)(A;;FA;;;BA)\0".encode_utf16().collect();
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut made = std::ptr::null_mut();
    // SAFETY: both texts end with a zero, and the rules are freed once.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(rules.as_ptr(), SDDL_REVISION_1, &mut made, std::ptr::null_mut()) == 0 {
            return Err(Error::last_os_error());
        }
        let done = SetFileSecurityW(path.as_ptr(), DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, made);
        let result = if done == 0 { Err(Error::last_os_error()) } else { Ok(()) };
        LocalFree(made);
        result
    }
}

/// Files of a page belong to the page alone.
#[cfg(not(any(unix, windows)))]
fn close(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn random_numbers_differ() {
        let (mut a, mut b) = ([0; 32], [0; 32]);
        assert!(super::random(&mut a) && super::random(&mut b));
        assert_ne!(a, b);
        assert!(!super::random(&mut []));
    }
}
