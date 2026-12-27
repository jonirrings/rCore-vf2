//! Minimal user signal handler test.

#![no_std]
#![no_main]

#[macro_use]
extern crate lab_apps;

const SIGUSR1: usize = 10;
const SYSCALL_SIGRETURN: usize = 139;

fn handler(_sig: usize) {
    println!("user signal handler called");
    lab_apps::syscall(SYSCALL_SIGRETURN, 0, 0, 0);
}

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    let mut action = lab_apps::SignalAction::default();
    action.handler = handler as *const () as usize;
    if lab_apps::sigaction(SIGUSR1, &action) < 0 {
        println!("signal: sigaction failed");
        lab_apps::exit(1);
    }
    let pid = lab_apps::syscall(172, 0, 0, 0) as usize;
    if lab_apps::kill(pid, SIGUSR1 as i32) < 0 {
        println!("signal: kill failed");
        lab_apps::exit(1);
    }
    println!("signal test passed!");
    lab_apps::exit(0);
}
