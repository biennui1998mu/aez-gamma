use std::{env, fs, path::Path};

fn main() {
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        leave_out_gcc_manifest();
    }
    tauri_build::build();
}

/// GCC links a manifest of its own into every program, next to the one Tauri makes, and Windows may
/// refuse a program with two. An empty object of the same name, found first, takes its place.
fn leave_out_gcc_manifest() {
    let out = env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    // A COFF header for x86-64 with no sections and no symbols.
    let mut object = [0u8; 20];
    object[..2].copy_from_slice(&0x8664u16.to_le_bytes());
    fs::write(Path::new(&out).join("default-manifest.o"), object).expect("the build folder should be writable");
    println!("cargo:rustc-link-arg-bins=-B{}", out.replace('\\', "/"));
}
