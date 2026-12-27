//! DTB-driven timer support using SBI TIME for programming and `rdtime` for reads.

use core::arch::asm;
use core::sync::atomic::{AtomicUsize, Ordering};

/// Timer interrupt frequency in Hz.
pub const TICKS_PER_SEC: usize = 100;

static TIMEBASE: AtomicUsize = AtomicUsize::new(0);
static INTERVAL: AtomicUsize = AtomicUsize::new(0);

/// Initialise the timer frequency from the DTB and compute the tick interval.
pub fn init(freq: u64) {
    if freq == 0 {
        crate::println!("[kernel] timer: invalid timebase-frequency 0");
        crate::sbi::shutdown();
    }
    let freq = freq as usize;
    let interval = freq / TICKS_PER_SEC;
    if interval == 0 {
        crate::println!("[kernel] timer: timebase {} Hz too low for 100 Hz", freq);
        crate::sbi::shutdown();
    }
    TIMEBASE.store(freq, Ordering::Relaxed);
    INTERVAL.store(interval, Ordering::Relaxed);
    crate::println!(
        "[kernel] timer: {} Hz, interval {} ticks",
        TICKS_PER_SEC,
        interval
    );
}

/// Read `time` CSR in ticks.
pub fn current_ticks() -> usize {
    let ticks: usize;
    unsafe {
        asm!("rdtime {}", out(reg) ticks, options(nomem, nostack, preserves_flags));
    }
    ticks
}

/// Program the next 100 Hz timer interrupt through SBI TIME.
pub fn set_next_trigger() {
    let interval = INTERVAL.load(Ordering::Relaxed);
    let now = current_ticks();
    let next = now.wrapping_add(interval);
    let err = crate::sbi::set_timer(next);
    if err != 0 {
        crate::println!("[kernel] timer: sbi_set_timer failed: {}", err);
    }
}

/// Convert ticks to seconds and microseconds using the DTB timebase.
pub fn ticks_to_time(ticks: usize) -> (usize, usize) {
    let freq = TIMEBASE.load(Ordering::Relaxed);
    if freq == 0 {
        return (0, 0);
    }
    (ticks / freq, (ticks % freq) * 1_000_000 / freq)
}
