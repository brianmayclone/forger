//! Translates the shaders to SPIR-V, so no compiler has to be installed.

use naga::{back::spv, front::wgsl, valid};

fn main() {
    println!("cargo:rerun-if-changed=src/rays.wgsl");
    let source = std::fs::read_to_string("src/rays.wgsl").unwrap();
    let module = wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    let mut check = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all());
    let info = check.validate(&module).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    let options = spv::Options { lang_version: (1, 4), ..Default::default() };
    let words = spv::write_vec(&module, &info, &options, None).unwrap();
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("rays.spv"), bytes).unwrap();
}
