//! Store to an unmapped address; the kernel should kill this app and continue.

#![no_std]
#![no_main]

extern crate lab_apps;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    unsafe {
        (0x0 as *mut u8).write_volatile(1);
    }
    lab_apps::println!("bad_address: FAIL: store did not fault");
    lab_apps::exit(1);
}
