//! Mutex contention test.

#![no_std]
#![no_main]

#[macro_use]
extern crate lab_apps;

static mut MUTEX_ID: usize = 0;
static mut COUNTER: usize = 0;

extern "C" fn worker(_arg: usize) -> ! {
    let id = unsafe { core::ptr::addr_of!(MUTEX_ID).read() };
    for _ in 0..100 {
        lab_apps::mutex_lock(id);
        unsafe {
            COUNTER += 1;
        }
        lab_apps::yield_();
        lab_apps::mutex_unlock(id);
    }
    lab_apps::exit(0)
}

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    let id = lab_apps::mutex_create(true);
    if id < 0 {
        println!("mutex create failed");
        lab_apps::exit(1);
    }
    unsafe {
        core::ptr::addr_of_mut!(MUTEX_ID).write(id as usize);
        core::ptr::addr_of_mut!(COUNTER).write(0);
    }
    let mut tids = [0usize; 4];
    for i in 0..4 {
        tids[i] = lab_apps::thread_create(worker as *const () as usize, 0) as usize;
    }
    for i in 0..4 {
        lab_apps::waittid(tids[i]);
    }
    let count = unsafe { core::ptr::addr_of!(COUNTER).read() };
    if count == 400 {
        println!("mutex test passed! counter={}", count);
        lab_apps::exit(0);
    }
    println!("mutex test failed counter={}", count);
    lab_apps::exit(1);
}
