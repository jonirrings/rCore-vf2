//! Read a supervisor CSR from U-mode; should raise illegal instruction.

#![no_std]
#![no_main]

extern crate lab_apps;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    let mut sstatus: usize;
    unsafe {
        core::arch::asm!("csrr {}, sstatus", out(reg) sstatus);
    }
    lab_apps::println!("bad_register: FAIL: got sstatus={:#x}", sstatus);
    lab_apps::exit(1);
}
