//! Minimal SBI wrappers used by the baseline kernel.
//!
//! These calls follow the standard RISC-V SBI v0.2+ calling convention:
//! arguments in a0-a5, function id in a6, extension id in a7, result in a0.

use core::arch::asm;

const EID_DBCN: usize = 0x4442_434e;
const FID_CONSOLE_WRITE_BYTE: usize = 2;

const EID_SRST: usize = 0x5352_5354;
const FID_SYSTEM_RESET: usize = 0;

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

/// Write one byte to the SBI debug console.
pub fn console_putchar(c: usize) {
    let _ = sbi_call(EID_DBCN, FID_CONSOLE_WRITE_BYTE, c & 0xff, 0);
}

/// Request a system shutdown through SBI SRST. Falls back to a halt loop.
pub fn shutdown() -> ! {
    let _ = sbi_call(EID_SRST, FID_SYSTEM_RESET, 0, 0);
    loop {
        unsafe { asm!("wfi", options(nomem, nostack, preserves_flags)) };
    }
}
