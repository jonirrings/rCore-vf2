//! Cooperative yield test task C.

#![no_std]
#![no_main]

#[macro_use]
extern crate lab_apps;

const WIDTH: usize = 10;
const HEIGHT: usize = 5;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    for i in 0..HEIGHT {
        let buf = [b'C'; WIDTH];
        println!(
            "{} [{}/{}]",
            core::str::from_utf8(&buf).unwrap(),
            i + 1,
            HEIGHT
        );
        lab_apps::yield_();
    }
    println!("Test write C OK!");
    lab_apps::exit(0);
}
