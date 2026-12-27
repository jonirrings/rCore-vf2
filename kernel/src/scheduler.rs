//! Round-robin task scheduler for lab3.
//!
//! Before paging is introduced, each task owns a fixed physical slot
//! containing its code at the bottom and stack at the top.

use core::cell::UnsafeCell;

use crate::config::{MAX_TASKS, USER_STACK_TOP};
use crate::loader;
use crate::paging;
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
    root: usize,
}

const EMPTY_TASK: Task = Task {
    frame: TrapFrame::zero(),
    state: TaskState::Exited,
    name: "",
    root: 0,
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

/// Load all embedded ELF applications into private Sv39 address spaces.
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
        match loader::load_elf(data) {
            Ok(loaded) => {
                let mut frame = TrapFrame::zero();
                frame.regs[2] = USER_STACK_TOP - 16;
                frame.sepc = loaded.entry;
                frame.sstatus = sstatus;
                s.tasks[i] = Task {
                    frame,
                    state: TaskState::Ready,
                    name,
                    root: loaded.root,
                };
                crate::println!(
                    "[kernel] task {}: entry {:#x}, stack top {:#x}, root {:#x}",
                    name,
                    loaded.entry,
                    frame.regs[2],
                    loaded.root
                );
            }
            Err(e) => {
                crate::println!(
                    "[kernel] scheduler: failed to load {}: {}",
                    name,
                    e
                );
                s.tasks[i] = Task {
                    frame: TrapFrame::zero(),
                    state: TaskState::Exited,
                    name,
                    root: 0,
                };
                s.failed += 1;
            }
        }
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
            paging::activate(s.tasks[next].root);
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
            paging::activate(s.tasks[next].root);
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

/// Return the first task's frame pointer and page-table root.
pub fn first_task() -> Option<(*const TrapFrame, usize)> {
    let s = sched();
    for i in 0..s.count {
        if s.tasks[i].state == TaskState::Ready {
            s.tasks[i].state = TaskState::Running;
            s.current = i;
            return Some((&s.tasks[i].frame as *const TrapFrame, s.tasks[i].root));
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
    let (first, first_root) = match first_task() {
        Some(task) => task,
        None => {
            crate::println!("[kernel] scheduler: no runnable tasks");
            crate::sbi::shutdown();
        }
    };
    paging::activate(first_root);
    trap::run_tasks(first);
    let (total, failed) = summary();
    crate::println!(
        "[kernel] scheduler complete: {} tasks, {} failed",
        total, failed
    );
    crate::sbi::shutdown();
}
