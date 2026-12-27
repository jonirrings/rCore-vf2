//! Semaphore blocking and wakeup test.

#![no_std]
#![no_main]

#[macro_use]
extern crate lab_apps;

static mut SEM_ID: usize = 0;

extern "C" fn worker(arg: usize) -> ! {
    let id = unsafe { core::ptr::addr_of!(SEM_ID).read() };
    lab_apps::semaphore_down(id);
    println!("semaphore worker {} acquired", arg);
    lab_apps::exit(arg as i32)
}

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    let id = lab_apps::semaphore_create(0);
    if id < 0 {
        println!("semaphore create failed");
        lab_apps::exit(1);
    }
    unsafe {
        core::ptr::addr_of_mut!(SEM_ID).write(id as usize);
    }
    let mut tids = [0usize; 2];
    for i in 0..2 {
        tids[i] = lab_apps::thread_create(worker as *const () as usize, i + 1) as usize;
    }
    let start = lab_apps::get_time_ms();
    while lab_apps::get_time_ms() < start + 30 {
        lab_apps::yield_();
    }
    lab_apps::semaphore_up(id as usize);
    lab_apps::semaphore_up(id as usize);
    let mut ok = true;
    for i in 0..2 {
        let code = lab_apps::waittid(tids[i]);
        if code != (i + 1) as isize {
            ok = false;
        }
    }
    if ok {
        println!("semaphore test passed!");
        lab_apps::exit(0);
    }
    println!("semaphore test failed");
    lab_apps::exit(1);
}
