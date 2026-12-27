//! Execute a privileged instruction from U-mode.

#![no_std]
#![no_main]

extern crate lab_apps;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    unsafe {
        core::arch::asm!("sret");
    }
    lab_apps::println!("bad_instruction: FAIL: sret did not fault");
    lab_apps::exit(1);
}
