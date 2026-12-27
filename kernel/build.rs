use std::env;
use std::fs;
use std::path::PathBuf;

const APPS: &[&str] = &[
    "shell",
    "hello",
    "yield0",
    "yield1",
    "yield2",
    "sleep",
    "power3",
    "power5",
    "power7",
    "bad_address",
    "bad_instruction",
    "bad_register",
];

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let images = manifest.join("../images/apps");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mut generated = String::from("/// Embedded user applications in launch order.\npub static APPS: &[(&str, &[u8])] = &[\n");
    for app in APPS {
        let src = images.join(format!("{app}.elf"));
        println!("cargo:rerun-if-changed={}", src.display());
        if !src.exists() {
            panic!(
                "missing {}. Build the lab apps first: run `cargo xtask build` from the repo root",
                src.display()
            );
        }
        let dst = out_dir.join(format!("{app}.elf"));
        fs::copy(&src, &dst).expect("copy app binary into OUT_DIR");
        generated.push_str(&format!(
            "    (\"{app}\", include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{app}.elf\"))),\n"
        ));
    }
    generated.push_str("];\n");
    fs::write(out_dir.join("apps.rs"), generated).expect("write generated app table");
}
