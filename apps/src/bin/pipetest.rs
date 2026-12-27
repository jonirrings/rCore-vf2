//! Basic pipe + fork test.

#![no_std]
#![no_main]

extern crate lab_apps;

const SYSCALL_FORK: usize = 220;
const SYSCALL_WAITPID: usize = 260;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    let mut fds = [0usize; 2];
    if lab_apps::pipe(&mut fds) < 0 {
        lab_apps::println!("pipe failed");
        lab_apps::exit(1);
    }
    let pid = lab_apps::syscall(SYSCALL_FORK, 0, 0, 0);
    if pid == 0 {
        lab_apps::close(fds[1]);
        let mut buf = [0u8; 32];
        let n = lab_apps::read(fds[0], &mut buf);
        lab_apps::close(fds[0]);
        if n > 0 && &buf[..n as usize] == b"Hello, world!" {
            lab_apps::println!("Read OK, child process exited!");
            lab_apps::exit(0);
        }
        lab_apps::println!("pipetest child failed n={}", n);
        lab_apps::exit(1);
    } else {
        lab_apps::close(fds[0]);
        let msg = b"Hello, world!";
        let n = lab_apps::write(fds[1], msg);
        lab_apps::close(fds[1]);
        let mut code: i32 = 0;
        lab_apps::syscall(
            SYSCALL_WAITPID,
            (-1isize) as usize,
            &mut code as *mut i32 as usize,
            0,
        );
        if n == msg.len() as isize && code == 0 {
            lab_apps::println!("pipetest passed!");
            lab_apps::exit(0);
        }
        lab_apps::println!("pipetest parent failed n={} code={}", n, code);
        lab_apps::exit(1);
    }
}
