//! Folders: where the files of the game are and where saved games go.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder of the user with forward slashes, as the game joins paths.
pub fn home() -> Option<String> {
    if crate::role::is_service() {
        // Its account has no folder of a user.
        let all = PathBuf::from(std::env::var_os("ProgramData")?).join("Forger Server");
        return Some(all.to_str()?.replace('\\', "/"));
    }
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).to_str()?.replace('\\', "/"))
}

/// Where saved games, settings and the log are.
pub fn own() -> Option<PathBuf> {
    Some(PathBuf::from(home()?).join(".forger"))
}

/// Textures, fonts and translations.
pub fn data() -> &'static Path {
    static DATA: OnceLock<PathBuf> = OnceLock::new();
    DATA.get_or_init(|| {
        if cfg!(target_os = "android") {
            return "/package".into();
        }
        if let Some(folder) = std::env::var_os("FORGER_DATA") {
            return folder.into();
        }
        let program = std::env::current_exe().and_then(|p| p.canonicalize()).unwrap_or_default();
        let beside = program.parent().unwrap_or(Path::new("."));
        // Beside the program, in a Mac bundle, below a Unix prefix.
        let places = ["data", "../Resources/data", "../share/forger"].map(|p| beside.join(p));
        places.iter().find(|p| p.is_dir()).unwrap_or(&places[0]).clone()
    })
}

/// The real place of a path of anyOS.
pub fn real(path: &str) -> PathBuf {
    for (there, here) in [("/Applications/Forger.app/", ""), ("/System/translations/", "translations/")] {
        if let Some(rest) = path.strip_prefix(there) {
            return data().join(here).join(rest);
        }
    }
    path.into()
}

/// Two letters of the language of the user.
pub fn language() -> String {
    // The page of the browser version and the activity set the variable.
    #[cfg(any(target_os = "android", target_family = "wasm"))]
    let system = || None;
    #[cfg(not(any(target_os = "android", target_family = "wasm")))]
    let system = sys_locale::get_locale;
    let set = std::env::var("FORGER_LANG").ok().or_else(system).unwrap_or_default();
    let short: String = set.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    if short.len() == 2 { short.to_lowercase() } else { "en".into() }
}
