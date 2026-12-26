//! Builds the way to DLSS if FORGER_NGX names the kit of NVIDIA. The kit has
//! a licence of its own and is no part of this repository. Without it the
//! crate says that there is no DLSS.

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(ngx)");
    println!("cargo:rerun-if-env-changed=FORGER_NGX");
    println!("cargo:rerun-if-changed=src/ngx.c");
    println!("cargo:rerun-if-changed=src/runtime.c");
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    let kit = PathBuf::from(var("FORGER_NGX"));
    if kit.as_os_str().is_empty() || var("CARGO_CFG_TARGET_OS") != "windows" {
        return;
    }
    let place = if var("CARGO_CFG_TARGET_ARCH") == "aarch64" { "lib/Windows_aarch64" } else { "lib/Windows_x86_64/x64" };
    let library = kit.join(place).join("nvsdk_ngx_s.lib");
    assert!(library.exists(), "FORGER_NGX has no {}", library.display());
    cc::Build::new().file("src/ngx.c").file("src/runtime.c").include(kit.join("include")).warnings(false).compile("forger_ngx");

    let out = var("OUT_DIR");
    std::fs::copy(&library, Path::new(&out).join("libnvsdk_ngx_s.a")).unwrap();
    // The library asks for parts of the compiler of Microsoft. What it needs
    // of them is in runtime.c, so empty ones do.
    for name in ["LIBCMT", "MSVCRT", "OLDNAMES", "libcpmt", "msvcprt"] {
        std::fs::write(Path::new(&out).join(format!("lib{name}.a")), "!<arch>\n").unwrap();
    }
    println!("cargo:rustc-link-search=native={out}");
    println!("cargo:rustc-link-lib=static:-bundle=nvsdk_ngx_s");
    for name in ["version", "advapi32", "user32", "setupapi", "cfgmgr32", "shlwapi"] {
        println!("cargo:rustc-link-lib=dylib={name}");
    }
    println!("cargo:rustc-cfg=ngx");
}
