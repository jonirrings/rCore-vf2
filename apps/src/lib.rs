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

pub const SYSCALL_YIELD: usize = 124;
pub const SYSCALL_GETTIMEOFDAY: usize = 169;

pub fn yield_() {
    syscall(SYSCALL_YIELD, 0, 0, 0);
}

#[repr(C)]
pub struct TimeVal {
    pub sec: usize,
    pub usec: usize,
}

pub fn get_time_ms() -> isize {
    let mut tv = TimeVal { sec: 0, usec: 0 };
    let ret = syscall(
        SYSCALL_GETTIMEOFDAY,
        &mut tv as *mut TimeVal as usize,
        0,
        0,
    );
    if ret == 0 {
        ((tv.sec & 0xffff) * 1000 + tv.usec / 1000) as isize
    } else {
        -1
    }
}


pub const SYSCALL_OPENAT: usize = 56;
pub const SYSCALL_CLOSE: usize = 57;
pub const SYSCALL_READ: usize = 63;
pub const SYSCALL_LIST: usize = 500;

pub fn read(fd: usize, buf: &mut [u8]) -> isize {
    syscall(SYSCALL_READ, fd, buf.as_mut_ptr() as usize, buf.len())
}

pub fn close(fd: usize) -> isize {
    syscall(SYSCALL_CLOSE, fd, 0, 0)
}

pub fn open_cstr(path: &[u8]) -> isize {
    syscall(SYSCALL_OPENAT, path.as_ptr() as usize, 0, 0)
}

pub fn list_dir(buf: &mut [u8]) -> isize {
    syscall(SYSCALL_LIST, buf.as_mut_ptr() as usize, buf.len(), 0)
}


pub const SYSCALL_PIPE: usize = 59;
pub const SYSCALL_KILL: usize = 129;
pub const SYSCALL_SIGACTION: usize = 134;

#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct SignalAction {
    pub handler: usize,
    pub mask: i32,
}

impl Default for SignalAction {
    fn default() -> Self {
        Self { handler: 0, mask: 0 }
    }
}

pub fn pipe(fds: &mut [usize; 2]) -> isize {
    syscall(SYSCALL_PIPE, fds.as_mut_ptr() as usize, 0, 0)
}

pub fn kill(pid: usize, signum: i32) -> isize {
    syscall(SYSCALL_KILL, pid, signum as usize, 0)
}

pub fn sigaction(signum: usize, action: &SignalAction) -> isize {
    syscall(SYSCALL_SIGACTION, signum, action as *const _ as usize, 0)
}

pub const SYSCALL_THREAD_CREATE: usize = 460;
pub const SYSCALL_WAITTID: usize = 462;
pub const SYSCALL_MUTEX_CREATE: usize = 463;
pub const SYSCALL_MUTEX_LOCK: usize = 464;
pub const SYSCALL_MUTEX_UNLOCK: usize = 466;
pub const SYSCALL_SEM_CREATE: usize = 467;
pub const SYSCALL_SEM_UP: usize = 468;
pub const SYSCALL_SEM_DOWN: usize = 470;
pub const SYSCALL_COND_CREATE: usize = 471;
pub const SYSCALL_COND_SIGNAL: usize = 472;
pub const SYSCALL_COND_WAIT: usize = 473;
pub const SYSCALL_GETTID: usize = 178;

pub fn thread_create(entry: usize, arg: usize) -> isize {
    syscall(SYSCALL_THREAD_CREATE, entry, arg, 0)
}

pub fn waittid(tid: usize) -> isize {
    syscall(SYSCALL_WAITTID, tid, 0, 0)
}

pub fn gettid() -> isize {
    syscall(SYSCALL_GETTID, 0, 0, 0)
}

pub fn mutex_create(blocking: bool) -> isize {
    syscall(SYSCALL_MUTEX_CREATE, blocking as usize, 0, 0)
}

pub fn mutex_lock(id: usize) -> isize {
    syscall(SYSCALL_MUTEX_LOCK, id, 0, 0)
}

pub fn mutex_unlock(id: usize) -> isize {
    syscall(SYSCALL_MUTEX_UNLOCK, id, 0, 0)
}

pub fn semaphore_create(count: usize) -> isize {
    syscall(SYSCALL_SEM_CREATE, count, 0, 0)
}

pub fn semaphore_up(id: usize) -> isize {
    syscall(SYSCALL_SEM_UP, id, 0, 0)
}

pub fn semaphore_down(id: usize) -> isize {
    syscall(SYSCALL_SEM_DOWN, id, 0, 0)
}

pub fn condvar_create() -> isize {
    syscall(SYSCALL_COND_CREATE, 0, 0, 0)
}

pub fn condvar_signal(id: usize) -> isize {
    syscall(SYSCALL_COND_SIGNAL, id, 0, 0)
}

pub fn condvar_wait(cond_id: usize, mutex_id: usize) -> isize {
    syscall(SYSCALL_COND_WAIT, cond_id, mutex_id, 0)
}
