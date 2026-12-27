//! SBI wrappers and extension probing.
//!
//! Calls follow the standard SBI v0.2+ convention: arguments in a0-a5,
//! function id in a6, extension id in a7, error in a0, value in a1.

use core::arch::asm;
use core::sync::atomic::{AtomicBool, Ordering};

const EID_BASE: usize = 0x10;
const FID_BASE_SPEC_VERSION: usize = 0;
const FID_BASE_PROBE_EXTENSION: usize = 3;

const FID_CONSOLE_READ: usize = 1;

const EID_TIME: usize = 0x5449_4d45;
const EID_SRST: usize = 0x5352_5354;
const EID_DBCN: usize = 0x4442_434e;
const FID_RESET: usize = 0;
const RESET_TYPE_SHUTDOWN: usize = 0;
const RESET_TYPE_COLD_REBOOT: usize = 1;
const RESET_TYPE_WARM_REBOOT: usize = 2;
const RESET_REASON_NONE: usize = 0;
const FID_CONSOLE_WRITE_BYTE: usize = 2;

const EID_LEGACY_SET_TIMER: usize = 0x00;
const EID_LEGACY_CONSOLE_PUTCHAR: usize = 0x01;
const EID_LEGACY_CONSOLE_GETCHAR: usize = 0x02;

static USE_DBCN: AtomicBool = AtomicBool::new(true);
static HAS_TIME: AtomicBool = AtomicBool::new(false);
static HAS_SRST: AtomicBool = AtomicBool::new(false);

/// SBI capabilities discovered at boot.
#[derive(Debug, Clone, Copy)]
pub struct Capabilities {
    /// SBI specification version (`major << 24 | minor`).
    pub spec_version: u32,
    /// SBI debug console extension is available.
    pub dbcn: bool,
    /// SBI TIME extension is available.
    pub time: bool,
    /// SBI system reset extension is available.
    pub srst: bool,
}

impl Capabilities {
    /// Major version number.
    pub fn major(&self) -> u32 {
        self.spec_version >> 24
    }

    /// Minor version number.
    pub fn minor(&self) -> u32 {
        self.spec_version & 0xff_ffff
    }
}

#[inline(always)]
fn sbi_call(eid: usize, fid: usize, arg0: usize, arg1: usize) -> (isize, isize) {
    let (err, value): (isize, isize);
    unsafe {
        asm!(
            "ecall",
            inlateout("a0") arg0 => err,
            inlateout("a1") arg1 => value,
            in("a6") fid,
            in("a7") eid,
            options(nostack, preserves_flags)
        );
    }
    (err, value)
}

#[inline(always)]
fn sbi_call3(
    eid: usize,
    fid: usize,
    arg0: usize,
    arg1: usize,
    arg2: usize,
) -> (isize, isize) {
    let (err, value): (isize, isize);
    unsafe {
        asm!(
            "ecall",
            inlateout("a0") arg0 => err,
            inlateout("a1") arg1 => value,
            in("a2") arg2,
            in("a6") fid,
            in("a7") eid,
            options(nostack, preserves_flags)
        );
    }
    (err, value)
}

fn probe_extension(eid: usize) -> bool {
    let (err, value) = sbi_call(EID_BASE, FID_BASE_PROBE_EXTENSION, eid, 0);
    err == 0 && value == 1
}

/// Probe SBI version and extensions, and select the console backend.
pub fn init() -> Capabilities {
    let (err, version) = sbi_call(EID_BASE, FID_BASE_SPEC_VERSION, 0, 0);
    let spec_version = if err == 0 { version as u32 } else { 0 };

    let dbcn = probe_extension(EID_DBCN);
    let time = probe_extension(EID_TIME);
    let srst = probe_extension(EID_SRST);

    USE_DBCN.store(dbcn, Ordering::Relaxed);
    HAS_TIME.store(time, Ordering::Relaxed);
    HAS_SRST.store(srst, Ordering::Relaxed);

    Capabilities {
        spec_version,
        dbcn,
        time,
        srst,
    }
}

/// Write one byte to the console (DBCN, or legacy putchar fallback).
pub fn console_putchar(c: usize) {
    if USE_DBCN.load(Ordering::Relaxed) {
        let _ = sbi_call(EID_DBCN, FID_CONSOLE_WRITE_BYTE, c & 0xff, 0);
    } else {
        let _ = sbi_call(EID_LEGACY_CONSOLE_PUTCHAR, 0, c & 0xff, 0);
    }
}

/// Read one byte from the console if available.
pub fn console_getchar() -> Option<u8> {
    if USE_DBCN.load(Ordering::Relaxed) {
        let mut byte = 0u8;
        let buf = &mut byte as *mut u8 as usize;
        let (err, count) = sbi_call3(EID_DBCN, FID_CONSOLE_READ, 1, buf, 0);
        if err == 0 && count == 1 {
            let b = unsafe { core::ptr::read_volatile(&byte) };
            return Some(b);
        }
        None
    } else {
        let (ret, _) = sbi_call(EID_LEGACY_CONSOLE_GETCHAR, 0, 0, 0);
        if (0..=255).contains(&ret) {
            Some(ret as u8)
        } else {
            None
        }
    }
}

/// Program the next timer interrupt using TIME, falling back to legacy SBI.
pub fn set_timer(stime: usize) -> isize {
    if HAS_TIME.load(Ordering::Relaxed) {
        sbi_call(EID_TIME, 0, stime, 0).0
    } else {
        sbi_call(EID_LEGACY_SET_TIMER, 0, stime, 0).0
    }
}

/// Request a system reset through SBI SRST (cold reboot, then warm reboot).
pub fn reboot() -> bool {
    if !HAS_SRST.load(Ordering::Relaxed) {
        return false;
    }
    for reset_type in [RESET_TYPE_COLD_REBOOT, RESET_TYPE_WARM_REBOOT] {
        let (err, _) = sbi_call(EID_SRST, FID_RESET, reset_type, RESET_REASON_NONE);
        if err == 0 {
            return true;
        }
    }
    false
}

/// Request a system shutdown through SBI SRST, falling back to reboot and halt.
pub fn shutdown() -> ! {
    if HAS_SRST.load(Ordering::Relaxed) {
        let (err, _) = sbi_call(
            EID_SRST,
            FID_RESET,
            RESET_TYPE_SHUTDOWN,
            RESET_REASON_NONE,
        );
        if err == 0 {
            loop {
                unsafe { asm!("wfi", options(nomem, nostack, preserves_flags)) };
            }
        }
        if reboot() {
            crate::println!("[kernel] SBI shutdown unsupported, requested reboot");
            loop {
                unsafe { asm!("wfi", options(nomem, nostack, preserves_flags)) };
            }
        }
    }
    crate::println!("[kernel] SBI shutdown/reboot unavailable, halted");
    loop {
        unsafe { asm!("wfi", options(nomem, nostack, preserves_flags)) };
    }
}
