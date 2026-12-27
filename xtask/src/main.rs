//! Host-side task runner for the rCore QEMU/VF2 experiments.
//!
//! Kept dependency-free so it builds with the stable host toolchain.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::net::{SocketAddr, TcpStream};
use std::process::{self, Command};
use std::time::Duration;

const KERNEL_ADDR: &str = "0x80200000";
const TARGET: &str = "riscv64gc-unknown-none-elf";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask must live below the repository root")
        .to_path_buf()
}

fn run(mut cmd: Command, what: &str) -> Result<(), String> {
    let status = cmd
        .status()
        .map_err(|e| format!("failed to start {what}: {e}"))?;
    if !status.success() {
        return Err(format!("{what} failed with {status}"));
    }
    Ok(())
}

fn doctor() -> Result<(), String> {
    let mut missing = false;
    for (program, args) in [
        ("rustc", &["--version"][..]),
        ("cargo", &["--version"][..]),
        ("rustup", &["show", "active-toolchain"][..]),
        ("qemu-system-riscv64", &["--version"][..]),
    ] {
        match Command::new(program).args(args).output() {
            Ok(out) if out.status.success() => {
                let text = String::from_utf8_lossy(&out.stdout);
                println!("[ok] {program}: {}", text.lines().next().unwrap_or(""));
            }
            Ok(out) => {
                missing = true;
                eprintln!(
                    "[!!] {program} failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
            }
            Err(e) => {
                missing = true;
                eprintln!("[!!] {program}: {e}");
            }
        }
    }
    let objcopy = find_objcopy().ok_or("neither llvm-objcopy nor rust-objcopy found")?;
    println!("[ok] objcopy: {}", objcopy.display());
    let fw = root().join("firmware/rustsbi-prototyper-jump.bin");
    if fw.exists() {
        println!("[ok] firmware: {}", fw.display());
    } else {
        missing = true;
        eprintln!("[!!] missing firmware: {}", fw.display());
    }
    if missing {
        Err("environment is incomplete".into())
    } else {
        Ok(())
    }
}

fn find_objcopy() -> Option<PathBuf> {
    for name in ["llvm-objcopy", "rust-objcopy"] {
        if let Ok(path) = which(name) {
            return Some(path);
        }
    }
    None
}

fn which(program: &str) -> Result<PathBuf, ()> {
    let path = env::var_os("PATH").ok_or(())?;
    for dir in env::split_paths(&path) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(())
}

const USER_APPS: &[&str] = &[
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

fn build_user_app() -> Result<(), String> {
    let root = root();
    let apps_dir = root.join("apps");
    let images = root.join("images/apps");
    let linkers = root.join("images/linkers");
    fs::create_dir_all(&images).map_err(|e| format!("create images/apps: {e}"))?;
    fs::create_dir_all(&linkers).map_err(|e| format!("create images/linkers: {e}"))?;
    let template = fs::read_to_string(apps_dir.join("linker.ld"))
        .map_err(|e| format!("read apps/linker.ld: {e}"))?;
    let objcopy = find_objcopy().ok_or("objcopy not found")?;

    for (idx, name) in USER_APPS.iter().enumerate() {
        let base = 0x8040_0000usize + idx * 0x40000usize;
        let script = template.replace(
            "BASE_ADDRESS = 0x80400000;",
            &format!("BASE_ADDRESS = 0x{base:x};"),
        );
        let linker = linkers.join(format!("{name}.ld"));
        fs::write(&linker, script).map_err(|e| format!("write {}: {e}", linker.display()))?;

        let mut build = Command::new("cargo");
        build
            .arg("rustc")
            .arg("--release")
            .arg("--bin")
            .arg(name)
            .arg("--")
            .arg(format!("-Clink-arg=-T{}", linker.display()))
            .current_dir(&apps_dir)
            .env_remove("RUSTC_WRAPPER");
        run(build, &format!("user app {name} build"))?;

        let elf = apps_dir
            .join("target")
            .join(TARGET)
            .join("release")
            .join(name);
        if !elf.exists() {
            return Err(format!("user ELF not found at {}", elf.display()));
        }
        let out = images.join(format!("{name}.bin"));
        let mut strip = Command::new(&objcopy);
        strip
            .arg("--strip-all")
            .arg("-O")
            .arg("binary")
            .arg(&elf)
            .arg(&out);
        run(strip, &format!("objcopy {name}"))?;
        println!("[build] {} (base {:#x})", out.display(), base);
    }
    Ok(())
}

fn build_kernel() -> Result<(PathBuf, PathBuf), String> {
    build_user_app()?;
    let root = root();
    let kernel_dir = root.join("kernel");
    let mut build = Command::new("cargo");
    build
        .arg("build")
        .arg("--release")
        .current_dir(&kernel_dir)
        // kache sets DW_AT_comp_dir to /proc/self/cwd, which breaks source
        // line breakpoints in editors. Keep kernel debug info unwrapped.
        .env_remove("RUSTC_WRAPPER");
    run(build, "kernel build")?;

    let elf = kernel_dir
        .join("target")
        .join(TARGET)
        .join("release")
        .join("kernel");
    if !elf.exists() {
        return Err(format!("kernel ELF not found at {}", elf.display()));
    }

    let images = root.join("images");
    fs::create_dir_all(&images).map_err(|e| format!("create images/: {e}"))?;
    let out_elf = images.join("kernel.elf");
    let out_bin = images.join("kernel.bin");
    fs::copy(&elf, &out_elf).map_err(|e| format!("copy kernel ELF: {e}"))?;

    let objcopy = find_objcopy().ok_or("objcopy not found")?;
    let mut strip = Command::new(objcopy);
    strip
        .arg("--strip-all")
        .arg("-O")
        .arg("binary")
        .arg(&elf)
        .arg(&out_bin);
    run(strip, "objcopy")?;
    println!("[build] {}", out_bin.display());
    Ok((out_elf, out_bin))
}

fn qemu_command(kernel_bin: &Path, debug: bool) -> Result<Command, String> {
    let root = root();
    let firmware = root.join("firmware/rustsbi-prototyper-jump.bin");
    if !firmware.exists() {
        return Err(format!("missing firmware {}", firmware.display()));
    }
    let mut qemu = Command::new("qemu-system-riscv64");
    qemu.arg("-machine")
        .arg("virt")
        .arg("-m")
        .arg("256M")
        .arg("-nographic")
        .arg("-bios")
        .arg(&firmware)
        .arg("-device")
        .arg(format!(
            "loader,file={},addr={KERNEL_ADDR}",
            kernel_bin.display()
        ));
    if debug {
        qemu.arg("-s").arg("-S");
    }
    Ok(qemu)
}

fn run_qemu() -> Result<(), String> {
    let (_, bin) = build_kernel()?;
    let qemu = qemu_command(&bin, false)?;
    println!("[run] launching QEMU (Ctrl-A X to quit)");
    run(qemu, "qemu")
}

fn debug_qemu() -> Result<(), String> {
    let (elf, bin) = build_kernel()?;
    let qemu = qemu_command(&bin, true)?;
    if TcpStream::connect_timeout(
        &"127.0.0.1:1234".parse::<SocketAddr>().unwrap(),
        Duration::from_millis(200),
    )
    .is_ok()
    {
        return Err("127.0.0.1:1234 is already in use; stop the old QEMU/debugger first".into());
    }
    println!("[debug] QEMU is waiting for GDB/LLDB on 127.0.0.1:1234");
    println!(
        "[debug] GDB:  gdb-multiarch -q {} -ex 'set architecture riscv:rv64' -ex 'target remote 127.0.0.1:1234'",
        elf.display()
    );
    println!("[debug] or:   gdb-multiarch -q -x debug/gdb/qemu.gdb");
    println!("[debug] LLDB: lldb -s debug/lldb/qemu.lldb");
    println!("[debug] Zed:  F4 -> QEMU kernel (LLDB remote attach)");
    println!("[debug] note: QEMU owns this terminal for serial output; use another terminal for the debugger");
    println!("[debug] note: Ubuntu gdb lacks RISC-V support; use gdb-multiarch");
    run(qemu, "qemu")
}

fn test_qemu() -> Result<(), String> {
    let (_, bin) = build_kernel()?;
    let mut qemu = qemu_command(&bin, false)?;
    let out = qemu
        .output()
        .map_err(|e| format!("failed to start qemu: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    print!("{stdout}");
    eprint!("{stderr}");
    if !out.status.success() {
        return Err(format!("qemu exited with {}", out.status));
    }
    for needle in [
        "[kernel] Hello, world!",
        "[kernel] timer: 100 Hz",
        "Test write A OK!",
        "Test write B OK!",
        "Test write C OK!",
        "get_time OK!",
        "Test sleep OK!",
        "Test power3 OK!",
        "Test power5 OK!",
        "Test power7 OK!",
        "task bad_address terminated with code -1",
        "task bad_instruction terminated with code -1",
        "task bad_register terminated with code -1",
        "[kernel] scheduler complete: 11 tasks, 3 failed",
    ] {
        if !stdout.contains(needle) {
            return Err(format!("expected output missing: {needle}"));
        }
    }
    println!("[test] lab3 output checks passed");
    Ok(())
}

fn clean() -> Result<(), String> {
    let root = root();
    for dir in ["kernel/target", "user/target", "apps/target", "images"] {
        let p = root.join(dir);
        if p.exists() {
            fs::remove_dir_all(&p).map_err(|e| format!("remove {}: {e}", p.display()))?;
        }
    }
    if root.join("images").exists() {
        let _ = fs::remove_dir_all(root.join("images"));
    }
    Ok(())
}

fn usage() {
    eprintln!("usage: cargo xtask <doctor|build|run|debug|test|clean>");
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("doctor") => doctor(),
        Some("build") => build_kernel().map(|_| ()),
        Some("run" | "qemu") => run_qemu(),
        Some("debug") => debug_qemu(),
        Some("test") => test_qemu(),
        Some("clean") => clean(),
        _ => {
            usage();
            process::exit(2);
        }
    };
    if let Err(e) = result {
        eprintln!("error: {e}");
        process::exit(1);
    }
}
