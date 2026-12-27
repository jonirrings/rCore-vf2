//! Kernel entry, platform discovery, paging and multitasking bring-up.

#![deny(missing_docs)]
#![deny(warnings)]
#![no_std]
#![no_main]

use core::arch::global_asm;

#[macro_use]
mod console;
mod config;
mod fs;
mod lang_items;
mod loader;
mod logging;
mod paging;
mod platform;
mod pmm;
mod sbi;
mod scheduler;
mod trap;

global_asm!(include_str!("entry.asm"));


/// Clear the BSS segment.
pub fn clear_bss() {
    extern "C" {
        fn sbss();
        fn ebss();
    }
    (sbss as *const () as usize..ebss as *const () as usize)
        .for_each(|a| unsafe { (a as *mut u8).write_volatile(0) });
}

/// Rust entry point called with `a0 = hartid`, `a1 = DTB address`.
#[no_mangle]
pub extern "C" fn rust_main(hart_id: usize, dtb_addr: usize) -> ! {
    clear_bss();
    let caps = sbi::init();
    logging::init();

    println!("[kernel] Hello, world!");
    let boot = platform::discover(hart_id, dtb_addr);
    let fdt = &boot.fdt;
    println!("[kernel] boot hart: {} (from a0)", boot.hart_id);
    println!("[kernel] DTB (a1): {:#x}", boot.dtb_addr);
    println!("[kernel] DTB total size: {} bytes", fdt.total_size);
    println!("[kernel] compatible: {}", fdt.compatible_str());
    println!(
        "[kernel] #address-cells: {}, #size-cells: {}",
        fdt.address_cells, fdt.size_cells
    );
    println!(
        "[kernel] memory: {:#x}..{:#x} ({} MiB)",
        fdt.memory_base,
        fdt.memory_base + fdt.memory_size,
        fdt.memory_size / (1024 * 1024)
    );
    println!("[kernel] timebase-frequency: {} Hz", fdt.timebase_frequency);
    platform::timer::init(fdt.timebase_frequency);
    let pmm_info = pmm::init(fdt, boot.dtb_addr);
    let initrd = fdt.initrd;
    paging::init(pmm_info.end, initrd);
    fs::init(initrd);
    match fdt.chosen_boot_hart {
        Some(h) => println!("[kernel] chosen boot-hartid: {}", h),
        None => println!("[kernel] chosen boot-hartid: <absent>"),
    }
    println!(
        "[kernel] SBI spec: {}.{}, DBCN={} TIME={} SRST={}",
        caps.major(),
        caps.minor(),
        caps.dbcn,
        caps.time,
        caps.srst
    );

    scheduler::run_all();
}
