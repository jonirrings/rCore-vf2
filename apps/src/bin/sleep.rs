//! Test DTB-based wall time and cooperative yielding.

#![no_std]
#![no_main]

#[macro_use]
extern crate lab_apps;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    let current_time = lab_apps::get_time_ms();
    if current_time <= 0 {
        println!("get_time FAIL");
        lab_apps::exit(1);
    }
    println!("get_time OK! {} ms", current_time);
    let wait_for = current_time + 300;
    while lab_apps::get_time_ms() < wait_for {
        lab_apps::yield_();
    }
    println!("Test sleep OK!");
    lab_apps::exit(0);
}
