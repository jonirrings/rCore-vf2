//! Pipe with a 3000-byte transfer across parent and child.

#![no_std]
#![no_main]

extern crate lab_apps;

const SYSCALL_FORK: usize = 220;
const SYSCALL_WAITPID: usize = 260;
const LENGTH: usize = 3000;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    let mut down = [0usize; 2];
    let mut up = [0usize; 2];
    if lab_apps::pipe(&mut down) < 0 || lab_apps::pipe(&mut up) < 0 {
        lab_apps::println!("pipe_large: pipe failed");
        lab_apps::exit(1);
    }
    let pid = lab_apps::syscall(SYSCALL_FORK, 0, 0, 0);
    if pid == 0 {
        lab_apps::close(down[1]);
        lab_apps::close(up[0]);
        let mut buf = [0u8; LENGTH];
        let n = lab_apps::read(down[0], &mut buf);
        lab_apps::close(down[0]);
        let sum: usize = buf[..n.max(0) as usize].iter().map(|&b| b as usize).sum();
        let mut msg = [0u8; 32];
        let mut v = sum;
        let mut len = 0usize;
        let mut digits = [0u8; 20];
        if v == 0 {
            digits[0] = b'0';
            len = 1;
        } else {
            while v > 0 {
                digits[len] = b'0' + (v % 10) as u8;
                v /= 10;
                len += 1;
            }
            digits[..len].reverse();
        }
        msg[..len].copy_from_slice(&digits[..len]);
        lab_apps::write(up[1], &msg[..len]);
        lab_apps::close(up[1]);
        if n == LENGTH as isize {
            lab_apps::println!("child read 3000 bytes");
            lab_apps::exit(0);
        }
        lab_apps::println!("child short read {}", n);
        lab_apps::exit(1);
    } else {
        lab_apps::close(down[0]);
        lab_apps::close(up[1]);
        let buf = [b'x'; LENGTH];
        let n = lab_apps::write(down[1], &buf);
        lab_apps::close(down[1]);
        let mut result = [0u8; 32];
        let rn = lab_apps::read(up[0], &mut result);
        lab_apps::close(up[0]);
        let mut code: i32 = 0;
        lab_apps::syscall(
            SYSCALL_WAITPID,
            (-1isize) as usize,
            &mut code as *mut i32 as usize,
            0,
        );
        let expected = (b'x' as usize) * LENGTH;
        let got = core::str::from_utf8(&result[..rn.max(0) as usize])
            .ok()
            .and_then(|s| s.parse::<usize>().ok());
        if n == LENGTH as isize && code == 0 && got == Some(expected) {
            lab_apps::println!("pipe_large_test passed!");
            lab_apps::exit(0);
        }
        lab_apps::println!("pipe_large_test failed");
        lab_apps::exit(1);
    }
}
