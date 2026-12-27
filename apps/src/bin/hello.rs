//! Hello world user program.

#![no_std]
#![no_main]

#[macro_use]
extern crate lab_apps;

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    println!("Hello, world from user mode program!");
    lab_apps::exit(0);
}
