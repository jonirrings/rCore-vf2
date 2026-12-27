//! Shared minimal user runtime for lab applications.

#![no_std]

use core::arch::asm;
use core::fmt::{self, Write};

pub const SYSCALL_WRITE: usize = 64;
pub const SYSCALL_EXIT: usize = 93;

#[inline(always)]
pub fn syscall(id: usize, arg0: usize, arg1: usize, arg2: usize) -> isize {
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

pub fn write(fd: usize, buf: &[u8]) -> isize {
    syscall(SYSCALL_WRITE, fd, buf.as_ptr() as usize, buf.len())
}

pub fn exit(code: i32) -> ! {
    syscall(SYSCALL_EXIT, code as usize, 0, 0);
    loop {
        unsafe { asm!("ebreak", options(noreturn)) };
    }
}

struct Writer;

impl Write for Writer {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        if write(1, s.as_bytes()) < 0 {
            return Err(fmt::Error);
        }
        Ok(())
    }
}

pub fn print_fmt(args: fmt::Arguments) {
    let _ = Writer.write_fmt(args);
}

#[macro_export]
macro_rules! print {
    ($fmt: literal $(, $($arg: tt)+)?) => {
        $crate::print_fmt(format_args!($fmt $(, $($arg)+)?));
    };
}

#[macro_export]
macro_rules! println {
    ($fmt: literal $(, $($arg: tt)+)?) => {
        $crate::print_fmt(format_args!(concat!($fmt, "\n") $(, $($arg)+)?));
    };
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    use core::fmt::Write;
    let mut w = Writer;
    let _ = w.write_fmt(format_args!("[user] panic: {}\n", info));
    exit(127);
}
