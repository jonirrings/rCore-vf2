//! Interactive lab5 shell: fork + exec + waitpid.

#![no_std]
#![no_main]

#[macro_use]
extern crate lab_apps;

const SYSCALL_READ: usize = 63;
const SYSCALL_FORK: usize = 220;
const SYSCALL_EXEC: usize = 221;
const SYSCALL_WAITPID: usize = 260;

fn read_line(buf: &mut [u8]) -> usize {
    let mut len = 0usize;
    loop {
        let mut c = [0u8; 1];
        let ret = lab_apps::syscall(SYSCALL_READ, 0, c.as_mut_ptr() as usize, 1);
        if ret == 1 {
            let b = c[0];
            if b == b'\n' {
                println!("");
                break;
            }
            if b == b'\r' {
                continue;
            }
            if b == 8 || b == 127 {
                if len > 0 {
                    len -= 1;
                    print!("{}", '\u{8}');
                }
                continue;
            }
            if len + 1 < buf.len() {
                buf[len] = b;
                len += 1;
                print!("{}", b as char);
            }
        } else {
            lab_apps::yield_();
        }
    }
    len
}

fn exec_child(name: &str) -> ! {
    let mut path = [0u8; 64];
    let bytes = name.as_bytes();
    let n = bytes.len().min(path.len() - 1);
    path[..n].copy_from_slice(&bytes[..n]);
    path[n] = 0;
    let args = [0usize; 1];
    let ret = lab_apps::syscall(SYSCALL_EXEC, path.as_ptr() as usize, args.as_ptr() as usize, 0);
    println!("exec {} failed: {}", name, ret);
    lab_apps::exit(1);
}

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    println!("rCore shell ready (type 'help', 'exit')");
    loop {
        print!("$ ");
        let mut buf = [0u8; 64];
        let len = read_line(&mut buf);
        if len == 0 {
            continue;
        }
        let cmd = match core::str::from_utf8(&buf[..len]) {
            Ok(s) => s.trim(),
            Err(_) => continue,
        };
        if cmd.is_empty() {
            continue;
        }
        if cmd == "exit" {
            break;
        }
        if cmd == "help" {
            println!("commands: ls cat <file> hello power3 power5 power7 yield0 yield1 yield2 sleep bad_address bad_instruction bad_register pipetest pipe_large signal threads mutex semaphore condvar exit");
            continue;
        }
        if cmd == "ls" {
            let mut buf = [0u8; 512];
            let n = lab_apps::list_dir(&mut buf);
            if n > 0 {
                lab_apps::write(1, &buf[..n as usize]);
            }
            continue;
        }
        if let Some(file) = cmd.strip_prefix("cat ") {
            let file = file.trim();
            let mut path = [0u8; 64];
            let bytes = file.as_bytes();
            let n = bytes.len().min(path.len() - 1);
            path[..n].copy_from_slice(&bytes[..n]);
            path[n] = 0;
            let fd = lab_apps::open_cstr(&path);
            if fd < 0 {
                println!("cat: {}: not found", file);
                continue;
            }
            let mut buf = [0u8; 128];
            loop {
                let r = lab_apps::read(fd as usize, &mut buf);
                if r <= 0 {
                    break;
                }
                lab_apps::write(1, &buf[..r as usize]);
            }
            lab_apps::close(fd as usize);
            continue;
        }
        let pid = lab_apps::syscall(SYSCALL_FORK, 0, 0, 0);
        if pid == 0 {
            exec_child(cmd);
        } else if pid > 0 {
            let mut status: i32 = 0;
            let waited = lab_apps::syscall(
                SYSCALL_WAITPID,
                (-1isize) as usize,
                &mut status as *mut i32 as usize,
                0,
            );
            println!("[shell] child {} exited with code {}", waited, status);
        } else {
            println!("fork failed: {}", pid);
        }
    }
    lab_apps::exit(0);
}
