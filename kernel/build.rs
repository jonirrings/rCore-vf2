use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let src = manifest.join("../images/hello.bin");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let dst = out_dir.join("hello.bin");
    println!("cargo:rerun-if-changed={}", src.display());
    if !src.exists() {
        panic!(
            "missing {}. Build the lab apps first: run `cargo xtask build` from the repo root",
            src.display()
        );
    }
    fs::copy(&src, &dst).expect("copy hello.bin into OUT_DIR");
}
