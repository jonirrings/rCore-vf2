//! Round-robin task scheduler for lab3.
//!
//! Before paging is introduced, each task owns a fixed physical slot
//! containing its code at the bottom and stack at the top.

use core::cell::UnsafeCell;

use crate::config::{MAX_TASKS, USER_BASE, USER_END, USER_STACK_MARGIN, USER_TASK_SLOT};
use crate::trap::{self, TrapFrame};

#[derive(Clone, Copy, PartialEq, Eq)]
enum TaskState {
    Ready,
    Running,
    Exited,
}

#[derive(Clone, Copy)]
struct Task {
    frame: TrapFrame,
    state: TaskState,
    name: &'static str,
}

const EMPTY_TASK: Task = Task {
    frame: TrapFrame::zero(),
    state: TaskState::Exited,
    name: "",
};

struct Scheduler {
    tasks: [Task; MAX_TASKS],
    count: usize,
    current: usize,
    finished: usize,
    failed: usize,
}

struct Global(UnsafeCell<Scheduler>);

// Single-hart kernel: scheduler state is only accessed with interrupts off or
// while running on the trap handler stack.
unsafe impl Sync for Global {}

static SCHED: Global = Global(UnsafeCell::new(Scheduler {
    tasks: [EMPTY_TASK; MAX_TASKS],
    count: 0,
    current: 0,
    finished: 0,
    failed: 0,
}));

fn sched() -> &'static mut Scheduler {
    unsafe { &mut *SCHED.0.get() }
}

/// Load all embedded applications into per-task memory slots.
pub fn init(apps: &[(&'static str, &'static [u8])]) {
    let s = sched();
    let count = apps.len().min(MAX_TASKS);
    if apps.len() > MAX_TASKS {
        crate::println!(
            "[kernel] scheduler: {} apps exceed MAX_TASKS={}",
            apps.len(),
            MAX_TASKS
        );
    }
    let sstatus = trap::user_initial_sstatus();
    for (i, (name, data)) in apps.iter().take(count).enumerate() {
        let base = USER_BASE + i * USER_TASK_SLOT;
        let slot_end = base + USER_TASK_SLOT;
        debug_assert!(slot_end <= USER_END);
        if data.len() > USER_TASK_SLOT - 0x1000 {
            crate::println!(
                "[kernel] scheduler: app {} too large ({:#x} bytes)",
                name,
                data.len()
            );
            s.tasks[i] = Task {
                frame: TrapFrame::zero(),
                state: TaskState::Exited,
                name,
            };
            s.failed += 1;
            continue;
        }
        unsafe {
            core::ptr::write_bytes(base as *mut u8, 0, USER_TASK_SLOT);
            core::ptr::copy_nonoverlapping(data.as_ptr(), base as *mut u8, data.len());
            core::arch::asm!("fence.i", options(nostack, preserves_flags));
        }
        let mut frame = TrapFrame::zero();
        frame.regs[2] = slot_end - USER_STACK_MARGIN;
        frame.sepc = base;
        frame.sstatus = sstatus;
        s.tasks[i] = Task {
            frame,
            state: TaskState::Ready,
            name,
        };
        crate::println!(
            "[kernel] task {}: code {:#x} ({} bytes), stack top {:#x}",
            name,
            base,
            data.len(),
            frame.regs[2]
        );
    }
    s.count = count;
    s.current = 0;
    s.finished = 0;
    crate::println!("[kernel] scheduler: {} tasks ready", count);
}

fn pick_next(s: &mut Scheduler) -> Option<usize> {
    if s.count == 0 {
        return None;
    }
    for step in 1..=s.count {
        let idx = (s.current + step) % s.count;
        if s.tasks[idx].state == TaskState::Ready {
            return Some(idx);
        }
    }
    None
}

/// Save the current trap frame and switch to the next ready task.
pub fn schedule(frame: &mut TrapFrame) {
    let s = sched();
    let cur = s.current;
    if s.tasks[cur].state == TaskState::Running {
        s.tasks[cur].frame = *frame;
        s.tasks[cur].state = TaskState::Ready;
    }
    match pick_next(s) {
        Some(next) => {
            s.tasks[next].state = TaskState::Running;
            s.current = next;
            *frame = s.tasks[next].frame;
        }
        None => {
            // Only the current task is runnable.
            s.tasks[cur].state = TaskState::Running;
            s.current = cur;
            *frame = s.tasks[cur].frame;
        }
    }
}

fn terminate_current(frame: &mut TrapFrame, code: i32) {
    let s = sched();
    let cur = s.current;
    let name = s.tasks[cur].name;
    s.tasks[cur].state = TaskState::Exited;
    s.finished += 1;
    if code != 0 {
        s.failed += 1;
    }
    crate::println!("[kernel] task {} terminated with code {}", name, code);
    match pick_next(s) {
        Some(next) => {
            s.tasks[next].state = TaskState::Running;
            s.current = next;
            *frame = s.tasks[next].frame;
        }
        None => {
            // No runnable task remains: leave scheduler mode and return to Rust.
            unsafe { trap::kernel_resume(0) };
        }
    }
}

/// Terminate the current task due to an exit syscall.
pub fn exit_current(frame: &mut TrapFrame, code: i32) {
    terminate_current(frame, code);
}

/// Terminate the current task after a user fault.
pub fn fault_current(frame: &mut TrapFrame, scause: usize, stval: usize) {
    let s = sched();
    let cur = s.current;
    let name = s.tasks[cur].name;
    let code = scause & !(1usize << 63);
    crate::println!(
        "[kernel] task {} fault: {} (code={}), stval={:#x}, sepc={:#x}",
        name,
        crate::trap::cause_name(code),
        code,
        stval,
        frame.sepc
    );
    terminate_current(frame, -1);
}

/// Return the first task's frame pointer, or `None` if nothing can run.
pub fn first_frame_ptr() -> Option<*const TrapFrame> {
    let s = sched();
    for i in 0..s.count {
        if s.tasks[i].state == TaskState::Ready {
            s.tasks[i].state = TaskState::Running;
            s.current = i;
            return Some(&s.tasks[i].frame as *const TrapFrame);
        }
    }
    None
}

/// Number of tasks and number of failed tasks.
pub fn summary() -> (usize, usize) {
    let s = sched();
    (s.count, s.failed)
}

/// Run applications as concurrent scheduled tasks until all have exited.
pub fn run_all(apps: &[(&'static str, &'static [u8])]) -> ! {
    init(apps);
    let first = match first_frame_ptr() {
        Some(frame) => frame,
        None => {
            crate::println!("[kernel] scheduler: no runnable tasks");
            crate::sbi::shutdown();
        }
    };
    trap::run_tasks(first);
    let (total, failed) = summary();
    crate::println!(
        "[kernel] scheduler complete: {} tasks, {} failed",
        total, failed
    );
    crate::sbi::shutdown();
}
