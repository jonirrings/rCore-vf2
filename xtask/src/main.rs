//! Host-side task runner for the rCore QEMU/VF2 experiments.
//!
//! Kept dependency-free so it builds with the stable host toolchain.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::net::{SocketAddr, TcpStream};
use std::process::{self, Command};
use std::time::Duration;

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
    "pipetest",
    "pipe_large",
    "signal",
    "threads",
    "mutex",
    "semaphore",
    "condvar",
];

fn build_user_app() -> Result<(), String> {
    let root = root();
    let apps_dir = root.join("apps");
    let images = root.join("images/apps");
    fs::create_dir_all(&images).map_err(|e| format!("create images/apps: {e}"))?;
    let mut build = Command::new("cargo");
    build
        .arg("build")
        .arg("--release")
        .arg("--bins")
        .current_dir(&apps_dir)
        .env_remove("RUSTC_WRAPPER");
    run(build, "user apps build")?;
    for name in USER_APPS {
        let elf = apps_dir
            .join("target")
            .join(TARGET)
            .join("release")
            .join(name);
        if !elf.exists() {
            return Err(format!("user ELF not found at {}", elf.display()));
        }
        let out = images.join(format!("{name}.elf"));
        fs::copy(&elf, &out).map_err(|e| format!("copy {name}.elf: {e}"))?;
        println!("[build] {}", out.display());
    }
    Ok(())
}

fn build_initramfs() -> Result<PathBuf, String> {
    let root = root();
    let fuse_dir = root.join("easy-fs-fuse");
    let mut build = Command::new("cargo");
    build
        .arg("build")
        .arg("--release")
        .current_dir(&fuse_dir)
        .env_remove("RUSTC_WRAPPER");
    run(build, "easy-fs-fuse build")?;
    let tool = fuse_dir.join("target/release/easy-fs-fuse");
    let out = root.join("images/initramfs.img");
    let mut cmd = Command::new(&tool);
    cmd.arg(&out)
        .arg(root.join("images/apps"))
        .arg(root.join("rootfs"))
        .current_dir(&root);
    run(cmd, "easy-fs-fuse")?;
    println!("[build] {}", out.display());
    Ok(out)
}

fn build_kernel() -> Result<(PathBuf, PathBuf, PathBuf), String> {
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
    let initrd = build_initramfs()?;
    Ok((out_elf, out_bin, initrd))
}

fn qemu_command(kernel_bin: &Path, initrd: &Path, debug: bool) -> Result<Command, String> {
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
        .arg("-kernel")
        .arg(kernel_bin)
        .arg("-initrd")
        .arg(initrd);
    if debug {
        qemu.arg("-s").arg("-S");
    }
    Ok(qemu)
}

fn run_qemu() -> Result<(), String> {
    let (_, bin, initrd) = build_kernel()?;
    let qemu = qemu_command(&bin, &initrd, false)?;
    println!("[run] launching QEMU (Ctrl-A X to quit)");
    run(qemu, "qemu")
}

fn debug_qemu() -> Result<(), String> {
    let (elf, bin, initrd) = build_kernel()?;
    let qemu = qemu_command(&bin, &initrd, true)?;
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
    use std::io::Write;
    use std::process::Stdio;
    let (_, bin, initrd) = build_kernel()?;
    let mut qemu = qemu_command(&bin, &initrd, false)?;
    qemu.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = qemu
        .spawn()
        .map_err(|e| format!("failed to start qemu: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("qemu stdin unavailable")?;
    let commands = [
        "hello",
        "power3",
        "power5",
        "power7",
        "yield0",
        "yield1",
        "yield2",
        "sleep",
        "bad_address",
        "bad_instruction",
        "bad_register",
        "ls",
        "cat test.txt",
        "pipetest",
        "pipe_large",
        "signal",
        "threads",
        "mutex",
        "semaphore",
        "condvar",
        "exit",
    ];
    std::thread::sleep(Duration::from_millis(300));
    for cmd in commands {
        stdin
            .write_all(format!("{cmd}\n").as_bytes())
            .map_err(|e| format!("write stdin: {e}"))?;
        stdin.flush().ok();
        std::thread::sleep(Duration::from_millis(150));
    }
    drop(stdin);
    let out = child
        .wait_with_output()
        .map_err(|e| format!("wait qemu: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    print!("{stdout}");
    eprint!("{stderr}");
    if !out.status.success() {
        return Err(format!("qemu exited with {}", out.status));
    }
    for needle in [
        "[kernel] easy-fs: mounted initrd",
        "[kernel] reserved: initrd",
        "hello from easy-fs initrd!",
        "pipetest passed!",
        "pipe_large_test passed!",
        "user signal handler called",
        "signal test passed!",
        "threads test passed!",
        "mutex test passed! counter=400",
        "semaphore test passed!",
        "condvar test passed!",
        "test.txt",
        "[kernel] init process: pid 1 (shell",
        "Test write A OK!",
        "Test write B OK!",
        "Test write C OK!",
        "get_time OK!",
        "Test sleep OK!",
        "Test power3 OK!",
        "Test power5 OK!",
        "Test power7 OK!",
        "fault: store/AMO page fault",
        "fault: illegal instruction",
        "[shell] child 10 exited with code -1",
        "[shell] child",
        "[kernel] scheduler complete",
    ] {
        if !stdout.contains(needle) {
            return Err(format!("expected output missing: {needle}"));
        }
    }
    println!("[test] lab8 output checks passed");
    Ok(())
}

fn package_vf2() -> Result<(), String> {
    let (_, kernel_bin, initrd) = build_kernel()?;
    let root = root();
    let dtb = root.join("dtbs/jh7110-starfive-visionfive-2-v1.3b.dtb");
    if !dtb.exists() {
        return Err(format!("missing VF2 DTB {}", dtb.display()));
    }
    let its = root.join("images/rcore-vf2.its");
    let content = format!(
        "/dts-v1/;\n/ {{\n    description = \"rCore VF2\";\n    #address-cells = <1>;\n    images {{\n        kernel {{\n            data = /incbin/(\"{}\");\n            type = \"kernel\";\n            arch = \"riscv\";\n            os = \"linux\";\n            compression = \"none\";\n            load = <0x80200000>;\n            entry = <0x80200000>;\n            hash {{ algo = \"sha256\"; }};\n        }};\n        fdt {{\n            data = /incbin/(\"{}\");\n            type = \"flat_dt\";\n            arch = \"riscv\";\n            compression = \"none\";\n            hash {{ algo = \"sha256\"; }};\n        }};\n        ramdisk {{\n            data = /incbin/(\"{}\");\n            type = \"ramdisk\";\n            arch = \"riscv\";\n            os = \"linux\";\n            compression = \"none\";\n            hash {{ algo = \"sha256\"; }};\n        }};\n    }};\n    configurations {{\n        default = \"conf-1\";\n        conf-1 {{\n            description = \"rCore kernel with initramfs\";\n            kernel = \"kernel\";\n            fdt = \"fdt\";\n            ramdisk = \"ramdisk\";\n        }};\n    }};\n}};\n",
        kernel_bin.display(),
        dtb.display(),
        initrd.display()
    );
    fs::write(&its, content).map_err(|e| format!("write {}: {e}", its.display()))?;
    let out = root.join("images/rcore-vf2.itb");
    let mut mk = Command::new("mkimage");
    mk.arg("-f").arg(&its).arg(&out);
    run(mk, "mkimage")?;
    let mut sha = Command::new("sha256sum");
    sha.arg(&kernel_bin).arg(&initrd).arg(&dtb).arg(&out);
    let status = sha
        .status()
        .map_err(|e| format!("failed to start sha256sum: {e}"))?;
    if !status.success() {
        return Err("sha256sum failed".into());
    }
    println!("[build] {}", out.display());
    Ok(())
}

fn clean() -> Result<(), String> {
    let root = root();
    for dir in ["kernel/target", "user/target", "apps/target", "easy-fs-fuse/target", "images"] {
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
    eprintln!("usage: cargo xtask <doctor|build|run|debug|test|package-vf2|clean>");
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("doctor") => doctor(),
        Some("build") => build_kernel().map(|_| ()),
        Some("run" | "qemu") => run_qemu(),
        Some("debug") => debug_qemu(),
        Some("test") => test_qemu(),
        Some("package-vf2") => package_vf2(),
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
