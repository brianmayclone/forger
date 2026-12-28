//! Gives the program its version, and its symbol and its kind on Windows.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    // The shared source also has test scenes built only by anyOS.
    println!(r#"cargo:rustc-check-cfg=cfg(feature, values("scenes"))"#);
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=FORGER_TAG");
    // A release is named by its number, v0.5.13. The game shows the version
    // of its package, so it gets that number.
    let tag = std::env::var("FORGER_TAG").unwrap_or_default();
    let version = tag.strip_prefix('v').map_or_else(|| std::env::var("CARGO_PKG_VERSION").unwrap(), String::from);
    println!("cargo:rustc-env=CARGO_PKG_VERSION={version}");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let root = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let server = std::env::var("CARGO_PKG_NAME").unwrap() == "forger_server";
    let name = if server { "Forger Server" } else { "Forger" };
    let icon = root.join("anyos/assets/platform-icons/forger/windows.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let numbers = format!("{},0", version.replace('.', ","));
    let icon = icon.display().to_string().replace('\\', "/");
    let text = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "{name}"
      VALUE "ProductName", "Forger"
      VALUE "FileVersion", "{version}"
      VALUE "ProductVersion", "{version}"
      VALUE "LegalCopyright", "MIT license"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let (source, object) = (out.join("forger.rc"), out.join("forger.res.o"));
    std::fs::write(&source, text).unwrap();
    // windres of llvm-mingw, which also brings the linker.
    let tool = format!("{}-w64-mingw32-windres", std::env::var("CARGO_CFG_TARGET_ARCH").unwrap());
    let done = Command::new(&tool).arg(&source).arg("-O").arg("coff").arg("-o").arg(&object).status();
    assert!(done.is_ok_and(|d| d.success()), "{tool} did not work, is llvm-mingw in PATH?");
    println!("cargo:rustc-link-arg-bins={}", object.display());
    // The server writes to the terminal it is started from.
    let kind = if server { "console" } else { "windows" };
    println!("cargo:rustc-link-arg-bins=-Wl,--subsystem,{kind}");
}
