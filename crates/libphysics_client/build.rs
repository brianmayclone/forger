//! libphysics is a shared library of anyOS with its own memory and panic
//! handler. This takes its source without those two.

use std::path::Path;

fn cut(source: &str, from: &str, to: &str) -> String {
    let begin = source.find(from).unwrap_or_else(|| panic!("libphysics has changed: no {from:?}"));
    let end = begin + source[begin..].find(to).expect("libphysics has changed") + to.len();
    format!("{}{}", &source[..begin], &source[end..])
}

fn main() {
    let sources = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../anyos/libs/libphysics/src");
    println!("cargo:rerun-if-changed={}", sources.display());
    let mut source = std::fs::read_to_string(sources.join("lib.rs")).expect("run tools/fetch_anyos.py first").replace("\r\n", "\n");
    for part in [("#![no_std]", "\n"), ("#![no_main]", "\n"), ("extern crate alloc;", "\n"), ("mod aabb;", "\n"), ("mod body;", "\n"), ("libheap::dll_allocator!", ";\n"), ("#[panic_handler]", "\n}\n")] {
        source = cut(&source, part.0, part.1);
    }
    let source = source.replace("\nuse aabb::", "\nuse crate::aabb::").replace("\nuse body::", "\nuse crate::body::");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("engine.rs"), source).unwrap();
}
