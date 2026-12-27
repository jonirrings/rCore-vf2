//! Minimal lab1 user program: writes a greeting and exits through ecall.

#![no_std]
#![no_main]

use core::arch::asm;
use core::panic::PanicInfo;

const SYSCALL_WRITE: usize = 64;
const SYSCALL_EXIT: usize = 93;

#[inline(always)]
fn syscall(id: usize, arg0: usize, arg1: usize, arg2: usize) -> isize {
    let ret: isize;
    unsafe {
        asm!(
            "ecall",
            inlateout("a0") arg0 => ret,
            in("a1") arg1,
            in("a2") arg2,
            in("a7") id,
            options(nostack, preserves_flags)
        );
    }
    ret
}

fn write(fd: usize, buf: &[u8]) -> isize {
    syscall(SYSCALL_WRITE, fd, buf.as_ptr() as usize, buf.len())
}

fn exit(code: i32) -> ! {
    syscall(SYSCALL_EXIT, code as usize, 0, 0);
    loop {
        unsafe { asm!("ebreak", options(noreturn)) };
    }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    let message = b"Hello, world from user mode program!\n";
    write(1, message);
    exit(0);
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    let _ = write(2, b"[user] panic\n");
    exit(127);
}
