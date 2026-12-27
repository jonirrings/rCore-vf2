//! Physical frame allocator backed by a static bitmap.

use core::cell::UnsafeCell;

use crate::platform::fdt::FdtInfo;

pub const PAGE_SIZE: usize = 4096;
pub const MAX_WINDOW: usize = 256 * 1024 * 1024;
const MAX_FRAMES: usize = MAX_WINDOW / PAGE_SIZE;
const BITMAP_WORDS: usize = MAX_FRAMES / 64;

struct Pmm {
    bitmap: [u64; BITMAP_WORDS],
    base: usize,
    end: usize,
    count: usize,
}

struct Global(UnsafeCell<Pmm>);

unsafe impl Sync for Global {}

static PMM: Global = Global(UnsafeCell::new(Pmm {
    bitmap: [u64::MAX; BITMAP_WORDS],
    base: 0,
    end: 0,
    count: 0,
}));

fn pmm() -> &'static mut Pmm {
    unsafe { &mut *PMM.0.get() }
}

/// Memory window summary for page-table setup and logs.
#[derive(Clone, Copy)]
pub struct PmmInfo {
    /// End of the managed physical window.
    pub end: usize,
}

fn align_up(v: usize, align: usize) -> usize {
    (v + align - 1) & !(align - 1)
}

fn overlaps(start: usize, end: usize, r_start: u64, r_size: u64) -> bool {
    let r_start = r_start as usize;
    let r_end = r_start.saturating_add(r_size as usize);
    start < r_end && r_start < end
}

/// Initialise the frame bitmap from DTB memory and reservation information.
pub fn init(fdt: &FdtInfo, dtb_addr: usize) -> PmmInfo {
    extern "C" {
        fn ekernel();
        fn skernel();
    }
    let kernel_start = skernel as *const () as usize;
    let kernel_end = ekernel as *const () as usize;
    let mem_base = fdt.memory_base as usize;
    let mem_end = (fdt.memory_base + fdt.memory_size) as usize;
    let base = align_up(kernel_end, PAGE_SIZE);
    let limit = base.saturating_add(MAX_WINDOW);
    let end = core::cmp::min(mem_end, limit) & !(2 * 1024 * 1024 - 1);
    if base >= end || base < mem_base {
        crate::println!(
            "[kernel] pmm: invalid managed window {:#x}..{:#x} (memory {:#x}..{:#x})",
            base,
            end,
            mem_base,
            mem_end
        );
        crate::sbi::shutdown();
    }
    let count = (end - base) / PAGE_SIZE;
    let s = pmm();
    s.base = base;
    s.end = end;
    s.count = count;
    for word in s.bitmap.iter_mut() {
        *word = u64::MAX;
    }
    let dtb_end = dtb_addr.saturating_add(fdt.total_size);
    let mut free_frames = 0usize;
    for i in 0..count {
        let frame = base + i * PAGE_SIZE;
        let frame_end = frame + PAGE_SIZE;
        let mut reserved = false;
        if overlaps(frame, frame_end, kernel_start as u64, (kernel_end - kernel_start) as u64)
            || overlaps(frame, frame_end, dtb_addr as u64, fdt.total_size as u64)
            || (frame < dtb_end && dtb_addr < frame_end)
        {
            reserved = true;
        }
        if let Some((start, end)) = fdt.initrd {
            if overlaps(frame, frame_end, start, end.saturating_sub(start)) {
                reserved = true;
            }
        }
        for &(r_start, r_size) in &fdt.reserved[..fdt.reserved_count] {
            if overlaps(frame, frame_end, r_start, r_size) {
                reserved = true;
            }
        }
        if !reserved {
            s.bitmap[i / 64] &= !(1u64 << (i % 64));
            free_frames += 1;
        }
    }
    crate::println!(
        "[kernel] pmm: managed {:#x}..{:#x} ({} MiB, {} frames, {} free)",
        base,
        end,
        (end - base) / (1024 * 1024),
        count,
        free_frames
    );
    crate::println!(
        "[kernel] reserved: kernel {:#x}..{:#x}, dtb {:#x}..{:#x}",
        kernel_start,
        kernel_end,
        dtb_addr,
        dtb_end
    );
    for i in 0..fdt.reserved_count {
        let (r_start, r_size) = fdt.reserved[i];
        crate::println!(
            "[kernel] reserved-memory[{}]: {:#x}..{:#x}",
            i,
            r_start,
            r_start as u64 + r_size
        );
    }
    if let Some((start, end)) = fdt.initrd {
        crate::println!("[kernel] reserved: initrd {:#x}..{:#x}", start, end);
    }
    PmmInfo { end }
}

/// Free one 4K physical frame previously returned by `alloc_frame`.
pub fn free_frame(addr: usize) {
    let s = pmm();
    if addr < s.base || addr >= s.end || (addr - s.base) % PAGE_SIZE != 0 {
        return;
    }
    let i = (addr - s.base) / PAGE_SIZE;
    s.bitmap[i / 64] &= !(1u64 << (i % 64));
}

/// Allocate and zero one 4K physical frame.
pub fn alloc_frame() -> Option<usize> {
    let s = pmm();
    for i in 0..s.count {
        let word = i / 64;
        let bit = 1u64 << (i % 64);
        if s.bitmap[word] & bit == 0 {
            s.bitmap[word] |= bit;
            let addr = s.base + i * PAGE_SIZE;
            unsafe {
                core::ptr::write_bytes(addr as *mut u8, 0, PAGE_SIZE);
            }
            return Some(addr);
        }
    }
    None
}
