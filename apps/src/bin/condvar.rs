//! Condition variable wait/signal test.

#![no_std]
#![no_main]

#[macro_use]
extern crate lab_apps;

static mut MUTEX_ID: usize = 0;
static mut COND_ID: usize = 0;
static mut FLAG: usize = 0;

extern "C" fn waiter(_arg: usize) -> ! {
    let m = unsafe { core::ptr::addr_of!(MUTEX_ID).read() };
    let c = unsafe { core::ptr::addr_of!(COND_ID).read() };
    lab_apps::mutex_lock(m as usize);
    loop {
        let flag = unsafe { core::ptr::addr_of!(FLAG).read() };
        if flag != 0 {
            break;
        }
        println!("waiter: waiting for flag");
        lab_apps::condvar_wait(c as usize, m as usize);
    }
    println!("waiter: flag set, unlocking");
    lab_apps::mutex_unlock(m as usize);
    lab_apps::exit(7)
}

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    let m = lab_apps::mutex_create(true);
    let c = lab_apps::condvar_create();
    if m < 0 || c < 0 {
        println!("condvar create failed m={} c={}", m, c);
        lab_apps::exit(1);
    }
    unsafe {
        core::ptr::addr_of_mut!(MUTEX_ID).write(m as usize);
        core::ptr::addr_of_mut!(COND_ID).write(c as usize);
        core::ptr::addr_of_mut!(FLAG).write(0);
    }
    let tid = lab_apps::thread_create(waiter as *const () as usize, 0) as usize;
    let start = lab_apps::get_time_ms();
    while lab_apps::get_time_ms() < start + 30 {
        lab_apps::yield_();
    }
    lab_apps::mutex_lock(m as usize);
    unsafe {
        core::ptr::addr_of_mut!(FLAG).write(1);
    }
    lab_apps::condvar_signal(c as usize);
    lab_apps::mutex_unlock(m as usize);
    let code = lab_apps::waittid(tid);
    if code == 7 {
        println!("condvar test passed!");
        lab_apps::exit(0);
    }
    println!("condvar test failed code={}", code);
    lab_apps::exit(1);
}
