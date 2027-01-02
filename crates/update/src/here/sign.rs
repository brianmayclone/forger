//! What a release consists of, signed by its maker.

use std::collections::HashMap;

use ed25519_compact::{PublicKey, Signature};

/// 64 hexadecimal digits. Without a key there are no updates.
const KEY: &str = match option_env!("FORGER_UPDATE_KEY") {
    Some(key) => key,
    // The package for Android is signed elsewhere, see docs/android.md.
    None if cfg!(target_os = "android") => include_str!("../../../../packaging/android/update-key.txt"),
    None => include_str!("../../../../packaging/update-key.txt"),
};

fn bytes<const N: usize>(hex: &str) -> Option<[u8; N]> {
    let hex = hex.trim();
    if hex.len() != N * 2 || !hex.is_ascii() {
        return None;
    }
    let mut out = [0; N];
    for (byte, i) in out.iter_mut().zip((0..).step_by(2)) {
        *byte = u8::from_str_radix(&hex[i..i + 2], 16).ok()?;
    }
    Some(out)
}

pub fn key() -> Option<PublicKey> {
    KEY.lines().find(|l| !l.starts_with('#') && !l.trim().is_empty()).and_then(bytes).map(PublicKey::new)
}

/// The files of a release with their SHA-256.
#[derive(Debug)]
pub struct List(HashMap<String, [u8; 32]>);

impl List {
    /// The first line names the release, so an old list cannot pass as new.
    pub fn read(key: &PublicKey, text: &[u8], signature: &[u8], tag: &str) -> Result<Self, String> {
        let signature = Signature::from_slice(signature).map_err(|_| "the signature is not one")?;
        key.verify(text, &signature).map_err(|_| "the signature is wrong")?;
        let text = std::str::from_utf8(text).map_err(|_| "the list is no text")?;
        let mut lines = text.lines();
        if lines.next() != Some(tag) {
            return Err("the list belongs to another version".into());
        }
        let line = |l: &str| l.split_once("  ").and_then(|(sum, name)| Some((name.to_string(), bytes(sum)?)));
        Ok(Self(lines.filter_map(line).collect()))
    }

    /// The archive of the game for this system. A release holds more than that,
    /// such as the server, which has nearly the same name.
    pub fn archive(&self) -> Option<(&str, &[u8; 32])> {
        if cfg!(target_os = "android") {
            return self.0.get_key_value("forger-android.apk").map(|(n, s)| (n.as_str(), s));
        }
        let system = match std::env::consts::OS {
            "macos" => "macos",
            "windows" => "windows",
            _ => "linux",
        };
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
        let part = format!("-{system}-{arch}");
        self.0.iter().find(|(name, _)| name.contains(&part) && !name.contains("server") && name.ends_with(".tar.gz") && !name.contains(['/', '\\'])).map(|(n, s)| (n.as_str(), s))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_compact::{KeyPair, Seed};

    #[test]
    fn only_signed_lists_of_this_version() {
        let pair = KeyPair::from_seed(Seed::new([7; 32]));
        let sum = "ab".repeat(32);
        let text = format!("v1.0.0\n{sum}  forger-1.0.0-linux-x64.tar.gz\n{sum}  forger-1.0.0-linux-arm64.tar.gz\n{sum}  forger-1.0.0-windows-x64-update.tar.gz\n");
        let signature = pair.sk.sign(text.as_bytes(), None);
        let read = |text: &str, tag: &str| List::read(&pair.pk, text.as_bytes(), signature.as_ref(), tag);
        let list = read(&text, "v1.0.0").unwrap();
        if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            assert_eq!(list.archive().unwrap(), ("forger-1.0.0-linux-x64.tar.gz", &[0xab; 32]));
        }
        assert!(read(&text, "v1.0.1").is_err());

        // The order is another one every time, so one look proves nothing.
        let names = ["forger-linux-x64.tar.gz", "forger-macos-arm64-update.tar.gz", "forger-windows-x64-update.tar.gz", "forger-windows-arm64-update.tar.gz", "forger-server-linux-x64.tar.gz", "forger-server-macos-arm64.tar.gz"];
        for _ in 0..50 {
            let list = List(names.iter().map(|n| (n.to_string(), [1; 32])).collect());
            assert!(list.archive().is_none_or(|(name, _)| !name.contains("server")));
        }
        assert!(read(&text.replace("ab", "ac"), "v1.0.0").is_err());
        let other = KeyPair::from_seed(Seed::new([8; 32]));
        assert!(List::read(&other.pk, text.as_bytes(), signature.as_ref(), "v1.0.0").is_err());
    }
}
