//! Sequential batch runner for lab2 user applications.

use crate::trap::{self, USER_APP_BASE, USER_STACK_TOP};

include!(concat!(env!("OUT_DIR"), "/apps.rs"));

const USER_MAX_SIZE: usize = USER_STACK_TOP - USER_APP_BASE - 0x10000;

/// Run all embedded user applications in order and shut down at the end.
pub fn run_all() -> ! {
    let total = APPS.len();
    println!("[kernel] batch: {} apps", total);
    let mut failed = 0usize;
    for (i, (name, data)) in APPS.iter().enumerate() {
        println!("[kernel] run app {}/{}: {}", i + 1, total, name);
        if data.len() > USER_MAX_SIZE {
            println!(
                "[kernel] app {} too large: {:#x} > {:#x}",
                name,
                data.len(),
                USER_MAX_SIZE
            );
            failed += 1;
            continue;
        }
        let clear = data.len().max(0x10000);
        unsafe {
            core::ptr::write_bytes(USER_APP_BASE as *mut u8, 0, clear);
            core::ptr::copy_nonoverlapping(data.as_ptr(), USER_APP_BASE as *mut u8, data.len());
            core::arch::asm!("fence.i", options(nostack, preserves_flags));
        }
        let code = trap::run_user(USER_APP_BASE, USER_STACK_TOP);
        println!("[kernel] app {} terminated with code {}", name, code);
        if code != 0 {
            failed += 1;
        }
    }
    println!(
        "[kernel] batch complete: {} apps, {} failed",
        total, failed
    );
    crate::sbi::shutdown();
}
