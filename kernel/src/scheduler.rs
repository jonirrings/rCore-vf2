//! Process scheduler and lab5 process-management syscalls.
//!
//! Each process owns an independent Sv39 page table and trap frame. The
//! initial process is the user shell; all other programs are executed through
//! `fork` + `exec`.

use core::cell::UnsafeCell;

use crate::config::{MAX_TASKS, USER_STACK_TOP};
use crate::fs::{self, FileInfo};
use crate::loader;
use crate::paging;
use crate::trap::{self, TrapFrame};

const MAX_FD: usize = 8;

#[derive(Clone, Copy)]
struct OpenFile {
    used: bool,
    info: FileInfo,
    offset: usize,
}

const EMPTY_OPEN: OpenFile = OpenFile {
    used: false,
    info: FileInfo {
        name: [0; 32],
        size: 0,
        first_block: 0,
        block_count: 0,
    },
    offset: 0,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProcState {
    Unused,
    Ready,
    Running,
    Blocked,
    Zombie,
}

#[derive(Clone, Copy)]
struct Process {
    frame: TrapFrame,
    state: ProcState,
    pid: usize,
    parent: usize,
    name: &'static str,
    root: usize,
    exit_code: i32,
    wait_pid: isize,
    wait_ptr: usize,
    files: [OpenFile; MAX_FD],
}

const EMPTY_PROC: Process = Process {
    frame: TrapFrame::zero(),
    state: ProcState::Unused,
    pid: 0,
    parent: 0,
    name: "",
    root: 0,
    exit_code: 0,
    wait_pid: 0,
    wait_ptr: 0,
    files: [EMPTY_OPEN; MAX_FD],
};

struct Scheduler {
    procs: [Process; MAX_TASKS],
    current: usize,
    next_pid: usize,
    total: usize,
    failed: usize,
}

struct Global(UnsafeCell<Scheduler>);

// Single-hart kernel: accessed with interrupts off or from the trap stack.
unsafe impl Sync for Global {}

static SCHED: Global = Global(UnsafeCell::new(Scheduler {
    procs: [EMPTY_PROC; MAX_TASKS],
    current: 0,
    next_pid: 1,
    total: 0,
    failed: 0,
}));

fn sched() -> &'static mut Scheduler {
    unsafe { &mut *SCHED.0.get() }
}

fn reset(s: &mut Scheduler) {
    for p in s.procs.iter_mut() {
        *p = EMPTY_PROC;
    }
    s.current = 0;
    s.next_pid = 1;
    s.total = 0;
    s.failed = 0;
}

fn pick_next(s: &mut Scheduler) -> Option<usize> {
    for step in 1..=MAX_TASKS {
        let idx = (s.current + step) % MAX_TASKS;
        if s.procs[idx].state == ProcState::Ready {
            return Some(idx);
        }
    }
    None
}

fn switch_to(s: &mut Scheduler, next: usize, frame: &mut TrapFrame) {
    s.procs[next].state = ProcState::Running;
    s.current = next;
    paging::activate(s.procs[next].root);
    *frame = s.procs[next].frame;
}

/// Save the current trap frame and switch to the next ready process.
pub fn schedule(frame: &mut TrapFrame) {
    let s = sched();
    let cur = s.current;
    if s.procs[cur].state == ProcState::Running {
        s.procs[cur].frame = *frame;
        s.procs[cur].state = ProcState::Ready;
    }
    match pick_next(s) {
        Some(next) => switch_to(s, next, frame),
        None => {
            s.procs[cur].state = ProcState::Running;
            s.procs[cur].frame = *frame;
            *frame = s.procs[cur].frame;
        }
    }
}

fn wake_parent_of_exit(s: &mut Scheduler, child_pid: usize, parent_pid: usize, code: i32) -> Option<(usize, usize)> {
    if parent_pid == 0 {
        return None;
    }
    for i in 0..MAX_TASKS {
        if s.procs[i].pid != parent_pid || s.procs[i].state == ProcState::Unused {
            continue;
        }
        if s.procs[i].state == ProcState::Blocked
            && (s.procs[i].wait_pid == -1 || s.procs[i].wait_pid == child_pid as isize)
        {
            let ptr = s.procs[i].wait_ptr;
            let _ = code;
            s.procs[i].frame.regs[10] = child_pid;
            s.procs[i].wait_pid = 0;
            s.procs[i].wait_ptr = 0;
            s.procs[i].state = ProcState::Ready;
            return Some((i, ptr));
        }
        break;
    }
    None
}

fn terminate_current(frame: &mut TrapFrame, code: i32) {
    let s = sched();
    let cur = s.current;
    let pid = s.procs[cur].pid;
    let parent = s.procs[cur].parent;
    let name = s.procs[cur].name;
    s.procs[cur].state = ProcState::Zombie;
    s.procs[cur].exit_code = code;
    if code != 0 {
        s.failed += 1;
    }
    crate::println!(
        "[kernel] process {} ({}) exited with code {}",
        pid,
        name,
        code
    );
    // Re-parent any children of the exiting process to the shell (pid 1).
    let shell_pid = 1;
    if pid != shell_pid {
        for i in 0..MAX_TASKS {
            if s.procs[i].state != ProcState::Unused && s.procs[i].parent == pid {
                s.procs[i].parent = shell_pid;
            }
        }
    }
    let woken = wake_parent_of_exit(s, pid, parent, code);
    let old_root = s.procs[cur].root;
    if woken.is_some() {
        // The waiting parent has received the status directly; reap now but
        // free the old address space only after switching away from its satp.
        s.procs[cur] = EMPTY_PROC;
    }
    let _ = frame;
    match pick_next(s) {
        Some(next) => {
            switch_to(s, next, frame);
            if let Some((_pidx, ptr)) = woken {
                // Parent page table is active now; write the exit status via
                // the user mapping (SUM=1 is set in task sstatus).
                unsafe {
                    core::arch::asm!("csrs sstatus, {}", in(reg) (1usize << 18), options(nomem, nostack, preserves_flags));
                    (ptr as *mut i32).write_volatile(code);
                }
                paging::free_user_space(old_root);
            }
        }
        None => unsafe { trap::kernel_resume(0) },
    }
}

/// Terminate the current process due to an exit syscall.
pub fn exit_current(frame: &mut TrapFrame, code: i32) {
    terminate_current(frame, code);
}

/// Terminate the current process after a user fault.
pub fn fault_current(frame: &mut TrapFrame, scause: usize, stval: usize) {
    let s = sched();
    let cur = s.current;
    let name = s.procs[cur].name;
    let pid = s.procs[cur].pid;
    let code = scause & !(1usize << 63);
    crate::println!(
        "[kernel] process {} ({}) fault: {} (code={}), stval={:#x}, sepc={:#x}",
        pid,
        name,
        crate::trap::cause_name(code),
        code,
        stval,
        frame.sepc
    );
    terminate_current(frame, -1);
}

fn alloc_slot(s: &mut Scheduler) -> Option<usize> {
    s.procs
        .iter()
        .position(|p| p.state == ProcState::Unused)
}

fn new_frame(entry: usize) -> TrapFrame {
    let mut frame = TrapFrame::zero();
    frame.regs[2] = USER_STACK_TOP - 16;
    frame.sepc = entry;
    frame.sstatus = trap::user_initial_sstatus();
    frame
}

/// Clone the current process into a child (fork).
pub fn fork_current(frame: &mut TrapFrame) {
    let s = sched();
    let cur = s.current;
    frame.sepc += 4;
    let parent_pid = s.procs[cur].pid;
    let parent_root = s.procs[cur].root;
    let parent_files = s.procs[cur].files;
    let Some(slot) = alloc_slot(s) else {
        frame.regs[10] = (-1isize) as usize;
        return;
    };
    let Some(child_root) = paging::clone_user_space(parent_root) else {
        crate::println!("[kernel] fork: out of memory");
        frame.regs[10] = (-1isize) as usize;
        return;
    };
    let pid = s.next_pid;
    s.next_pid += 1;
    let mut child_frame = *frame;
    child_frame.regs[10] = 0;
    s.procs[slot] = Process {
        frame: child_frame,
        state: ProcState::Ready,
        pid,
        parent: parent_pid,
        name: s.procs[cur].name,
        root: child_root,
        exit_code: 0,
        wait_pid: 0,
        wait_ptr: 0,
        files: parent_files,
    };
    s.total += 1;
    frame.regs[10] = pid;
    crate::println!("[kernel] fork: pid {} -> pid {}", parent_pid, pid);
}

/// Replace the current process image with an ELF from easy-fs.
pub fn exec_current(frame: &mut TrapFrame, name: &str) -> bool {
    let s = sched();
    let cur = s.current;
    let pid = s.procs[cur].pid;
    let old_root = s.procs[cur].root;
    let app_name = name.trim_start_matches('/');
    let loaded = match loader::load_elf_by_name(app_name) {
        Ok(loaded) => loaded,
        Err(e) => {
            crate::println!("[kernel] exec {} failed: {}", app_name, e);
            frame.regs[10] = (-1isize) as usize;
            frame.sepc += 4;
            return false;
        }
    };
    let new_frame = new_frame(loaded.entry);
    // Names in the process table are &'static str; use a small fixed table lookup.
    let display_name: &'static str = match app_name {
        "shell" => "shell",
        "hello" => "hello",
        "power3" => "power3",
        "power5" => "power5",
        "power7" => "power7",
        "yield0" => "yield0",
        "yield1" => "yield1",
        "yield2" => "yield2",
        "sleep" => "sleep",
        "bad_address" => "bad_address",
        "bad_instruction" => "bad_instruction",
        "bad_register" => "bad_register",
        _ => "app",
    };
    let s = sched();
    s.procs[cur].root = loaded.root;
    s.procs[cur].name = display_name;
    s.procs[cur].frame = new_frame;
    s.procs[cur].state = ProcState::Running;
    s.procs[cur].files = [EMPTY_OPEN; MAX_FD];
    *frame = new_frame;
    paging::activate(loaded.root);
    paging::free_user_space(old_root);
    crate::println!("[kernel] exec pid {} -> {} (entry {:#x})", pid, app_name, loaded.entry);
    true
}

/// Block until one of the current process's children exits.
pub fn wait_current(frame: &mut TrapFrame, target: isize, code_ptr: usize) {
    let s = sched();
    let cur = s.current;
    let pid = s.procs[cur].pid;
    if !paging::is_user_writable(code_ptr, core::mem::size_of::<i32>()) {
        frame.regs[10] = (-1isize) as usize;
        frame.sepc += 4;
        return;
    }
    // Reap an already-zombie child if present.
    for i in 0..MAX_TASKS {
        let p = &s.procs[i];
        if p.state == ProcState::Zombie
            && p.parent == pid
            && (target == -1 || p.pid == target as usize)
        {
            let child_pid = p.pid;
            let code = p.exit_code;
            let root = p.root;
            s.procs[i] = EMPTY_PROC;
            unsafe {
                (code_ptr as *mut i32).write_volatile(code);
            }
            paging::free_user_space(root);
            frame.regs[10] = child_pid;
            frame.sepc += 4;
            return;
        }
    }
    // Check whether a matching live child exists.
    let mut has_child = false;
    for i in 0..MAX_TASKS {
        let p = &s.procs[i];
        if p.state != ProcState::Unused
            && p.state != ProcState::Zombie
            && p.parent == pid
            && (target == -1 || p.pid == target as usize)
        {
            has_child = true;
            break;
        }
    }
    if !has_child {
        frame.regs[10] = (-1isize) as usize;
        frame.sepc += 4;
        return;
    }
    // Block the parent until a child exits.
    frame.sepc += 4;
    s.procs[cur].frame = *frame;
    s.procs[cur].state = ProcState::Blocked;
    s.procs[cur].wait_pid = target;
    s.procs[cur].wait_ptr = code_ptr;
    match pick_next(s) {
        Some(next) => switch_to(s, next, frame),
        None => unsafe { trap::kernel_resume(0) },
    }
}

/// Open a file from the easy-fs root directory for the current process.
pub fn open_current(name: &str, _flags: usize) -> isize {
    let s = sched();
    let cur = s.current;
    let Some(info) = fs::find(name) else {
        return -1;
    };
    for fd in 3..MAX_FD {
        if !s.procs[cur].files[fd].used {
            s.procs[cur].files[fd] = OpenFile {
                used: true,
                info,
                offset: 0,
            };
            return fd as isize;
        }
    }
    -1
}

/// Close a file descriptor of the current process.
pub fn close_current(fd: usize) -> isize {
    if !(3..MAX_FD).contains(&fd) {
        return -1;
    }
    let s = sched();
    let cur = s.current;
    if !s.procs[cur].files[fd].used {
        return -1;
    }
    s.procs[cur].files[fd] = EMPTY_OPEN;
    0
}

/// Read from an open file fd into a validated user buffer slice.
pub fn read_fd_current(fd: usize, buf: &mut [u8]) -> isize {
    if !(3..MAX_FD).contains(&fd) {
        return -1;
    }
    let s = sched();
    let cur = s.current;
    let file = &mut s.procs[cur].files[fd];
    if !file.used {
        return -1;
    }
    let n = fs::read_at(&file.info, file.offset, buf);
    file.offset += n;
    n as isize
}

/// Return the current process id./// Return the current process id.
pub fn current_pid() -> usize {
    let s = sched();
    s.procs[s.current].pid
}

/// Start the shell and run until no runnable process remains.
pub fn run_all() -> ! {
    let s = sched();
    reset(s);
    let name = "shell";
    let loaded = match loader::load_elf_by_name(name) {
        Ok(loaded) => loaded,
        Err(e) => {
            crate::println!("[kernel] failed to load shell: {}", e);
            crate::sbi::shutdown();
        }
    };
    let frame = new_frame(loaded.entry);
    s.procs[0] = Process {
        frame,
        state: ProcState::Running,
        pid: 1,
        parent: 0,
        name,
        root: loaded.root,
        exit_code: 0,
        wait_pid: 0,
        wait_ptr: 0,
        files: [EMPTY_OPEN; MAX_FD],
    };
    s.current = 0;
    s.next_pid = 2;
    s.total = 1;
    crate::println!(
        "[kernel] init process: pid 1 ({}) entry {:#x} root {:#x}",
        name,
        loaded.entry,
        loaded.root
    );
    paging::activate(loaded.root);
    trap::run_tasks(&s.procs[0].frame as *const TrapFrame);
    crate::println!(
        "[kernel] scheduler complete: {} processes, {} failed",
        s.total,
        s.failed
    );
    crate::sbi::shutdown();
}
