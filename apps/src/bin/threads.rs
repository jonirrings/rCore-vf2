//! Thread creation and waittid test.

#![no_std]
#![no_main]

#[macro_use]
extern crate lab_apps;

extern "C" fn worker(arg: usize) -> ! {
    println!("thread {} running", arg);
    let mut x = arg;
    for _ in 0..1000 {
        lab_apps::yield_();
    }
    x += 1;
    lab_apps::exit((arg + x) as i32) // always 2*arg + 1
}

#[no_mangle]
#[link_section = ".text.entry"]
pub extern "C" fn _start() -> ! {
    let args = [11usize, 22, 33];
    let mut tids = [0usize; 3];
    for i in 0..3 {
        tids[i] = lab_apps::thread_create(worker as *const () as usize, args[i]) as usize;
    }
    for i in 0..3 {
        let code = lab_apps::waittid(tids[i]);
        let expected = (2 * args[i] + 1) as isize;
        if code != expected {
            println!("threads: tid {} got {} expected {}", tids[i], code, expected);
            lab_apps::exit(1);
        }
        println!("thread#{} exited with code {}", tids[i], code);
    }
    println!("threads test passed!");
    lab_apps::exit(0);
}
