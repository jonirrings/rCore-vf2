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
use crate::pmm;
use crate::trap::{self, TrapFrame};

const MAX_FD: usize = 16;
const MAX_PIPES: usize = 8;
const PIPE_SIZE: usize = 4096;
const NSIG: usize = 32;
const MAX_SIGDEPTH: usize = 4;

#[derive(Clone, Copy)]
enum FdKind {
    Empty,
    File { info: FileInfo, offset: usize },
    PipeRead(usize),
    PipeWrite(usize),
}

const EMPTY_FD: FdKind = FdKind::Empty;

#[derive(Clone, Copy)]
struct Pipe {
    used: bool,
    buf: [u8; PIPE_SIZE],
    read_pos: usize,
    write_pos: usize,
    count: usize,
    readers: usize,
    writers: usize,
}

const EMPTY_PIPE: Pipe = Pipe {
    used: false,
    buf: [0; PIPE_SIZE],
    read_pos: 0,
    write_pos: 0,
    count: 0,
    readers: 0,
    writers: 0,
};

struct Pipes(UnsafeCell<[Pipe; MAX_PIPES]>);
unsafe impl Sync for Pipes {}
static PIPES: Pipes = Pipes(UnsafeCell::new([EMPTY_PIPE; MAX_PIPES]));

fn pipes() -> &'static mut [Pipe; MAX_PIPES] {
    unsafe { &mut *PIPES.0.get() }
}

#[derive(Clone, Copy)]
struct SignalSaved {
    frame: TrapFrame,
    mask: u32,
}

const EMPTY_SIGNAL_SAVED: SignalSaved = SignalSaved {
    frame: TrapFrame::zero(),
    mask: 0,
};

const MAX_SYNC: usize = 16;
const THREAD_STACK_REGION: usize = 0x2000_0000;
const THREAD_STACK_STRIDE: usize = 0x2_0000;
const THREAD_STACK_PAGES: usize = 8;

#[derive(Clone, Copy)]
struct Mutex {
    used: bool,
    locked: bool,
    owner: usize,
    blocking: bool,
}

const EMPTY_MUTEX: Mutex = Mutex {
    used: false,
    locked: false,
    owner: 0,
    blocking: false,
};

#[derive(Clone, Copy)]
struct Semaphore {
    used: bool,
    count: usize,
}

const EMPTY_SEM: Semaphore = Semaphore {
    used: false,
    count: 0,
};

#[derive(Clone, Copy)]
struct Condvar {
    used: bool,
}

const EMPTY_COND: Condvar = Condvar { used: false };

struct SyncState {
    mutexes: [Mutex; MAX_SYNC],
    sems: [Semaphore; MAX_SYNC],
    conds: [Condvar; MAX_SYNC],
}

struct SyncGlobal(UnsafeCell<SyncState>);
unsafe impl Sync for SyncGlobal {}
static SYNC: SyncGlobal = SyncGlobal(UnsafeCell::new(SyncState {
    mutexes: [EMPTY_MUTEX; MAX_SYNC],
    sems: [EMPTY_SEM; MAX_SYNC],
    conds: [EMPTY_COND; MAX_SYNC],
}));

fn syncs() -> &'static mut SyncState {
    unsafe { &mut *SYNC.0.get() }
}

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
    wait_pipe: i16,
    wait_write: bool,
    files: [FdKind; MAX_FD],
    sig_actions: [usize; NSIG],
    sig_mask: u32,
    sig_pending: u32,
    sig_saved: [SignalSaved; MAX_SIGDEPTH],
    sig_depth: usize,
    tgid: usize,
    is_thread: bool,
    wait_is_tid: bool,
    wait_sync: u8,
    wait_sync_id: i16,
    wait_mutex_id: i16,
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
    wait_pipe: -1,
    wait_write: false,
    files: [EMPTY_FD; MAX_FD],
    sig_actions: [0; NSIG],
    sig_mask: 0,
    sig_pending: 0,
    sig_saved: [EMPTY_SIGNAL_SAVED; MAX_SIGDEPTH],
    sig_depth: 0,
    tgid: 0,
    is_thread: false,
    wait_is_tid: false,
    wait_sync: 0,
    wait_sync_id: -1,
    wait_mutex_id: -1,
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

fn wake_parent_of_exit(s: &mut Scheduler, child_pid: usize, child_is_thread: bool, parent_pid: usize, code: i32) -> Option<(usize, usize)> {
    if parent_pid == 0 {
        return None;
    }
    for i in 0..MAX_TASKS {
        if s.procs[i].pid != parent_pid || s.procs[i].state == ProcState::Unused {
            continue;
        }
        if s.procs[i].state == ProcState::Blocked
            && s.procs[i].wait_sync == 0
            && ((s.procs[i].wait_is_tid && child_is_thread && s.procs[i].wait_pid == child_pid as isize)
                || (!s.procs[i].wait_is_tid && !child_is_thread && (s.procs[i].wait_pid == -1 || s.procs[i].wait_pid == child_pid as isize)))
        {
            let ptr = s.procs[i].wait_ptr;
            if s.procs[i].wait_is_tid {
                s.procs[i].frame.regs[10] = code as usize;
            } else {
                s.procs[i].frame.regs[10] = child_pid;
            }
            s.procs[i].wait_is_tid = false;
            s.procs[i].wait_pid = 0;
            s.procs[i].wait_ptr = 0;
            s.procs[i].state = ProcState::Ready;
            return Some((i, ptr));
        }
        break;
    }
    None
}

fn release_root_if_unused(s: &Scheduler, root: usize) {
    if root == 0 {
        return;
    }
    for p in s.procs.iter() {
        if p.state != ProcState::Unused && p.root == root {
            return;
        }
    }
    paging::free_user_space(root);
}

fn terminate_current(frame: &mut TrapFrame, code: i32) {
    let s = sched();
    let cur = s.current;
    let pid = s.procs[cur].pid;
    let parent = s.procs[cur].parent;
    let name = s.procs[cur].name;
    close_all_fds(s, cur);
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
    let woken = wake_parent_of_exit(s, pid, s.procs[cur].is_thread, parent, code);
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
                if ptr != 0 {
                    // Parent page table is active now; write the exit status via
                    // the user mapping (SUM=1 is set in task sstatus).
                    unsafe {
                        core::arch::asm!("csrs sstatus, {}", in(reg) (1usize << 18), options(nomem, nostack, preserves_flags));
                        (ptr as *mut i32).write_volatile(code);
                    }
                }
                release_root_if_unused(s, old_root);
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
    let parent_actions = s.procs[cur].sig_actions;
    let parent_mask = s.procs[cur].sig_mask;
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
        wait_pipe: -1,
        wait_write: false,
        files: parent_files,
        sig_actions: parent_actions,
        sig_mask: parent_mask,
        sig_pending: 0,
        sig_saved: [EMPTY_SIGNAL_SAVED; MAX_SIGDEPTH],
        sig_depth: 0,
        tgid: pid,
        is_thread: false,
        wait_is_tid: false,
        wait_sync: 0,
        wait_sync_id: -1,
        wait_mutex_id: -1,
    };
    increment_pipe_refs(&parent_files);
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
        "pipetest" => "pipetest",
        "pipe_large" => "pipe_large",
        "signal" => "signal",
        "threads" => "threads",
        "mutex" => "mutex",
        "semaphore" => "semaphore",
        "condvar" => "condvar",
        _ => "app",
    };
    let s = sched();
    s.procs[cur].root = loaded.root;
    s.procs[cur].name = display_name;
    s.procs[cur].frame = new_frame;
    s.procs[cur].state = ProcState::Running;
    close_all_fds(s, cur);
    s.procs[cur].sig_actions = [0; NSIG];
    s.procs[cur].sig_mask = 0;
    s.procs[cur].sig_pending = 0;
    s.procs[cur].sig_depth = 0;
    s.procs[cur].wait_is_tid = false;
    s.procs[cur].wait_sync = 0;
    s.procs[cur].wait_sync_id = -1;
    s.procs[cur].wait_mutex_id = -1;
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
            && !p.is_thread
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
            release_root_if_unused(s, root);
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
            && !p.is_thread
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
    s.procs[cur].wait_is_tid = false;
    s.procs[cur].wait_sync = 0;
    match pick_next(s) {
        Some(next) => switch_to(s, next, frame),
        None => unsafe { trap::kernel_resume(0) },
    }
}

/// Result of a potentially blocking fd read/write.
pub enum IoResult {
    Done(isize),
    Blocked,
}

fn increment_pipe_refs(files: &[FdKind; MAX_FD]) {
    let ps = pipes();
    for f in files.iter().skip(3) {
        match *f {
            FdKind::PipeRead(id) if id < MAX_PIPES => ps[id].readers += 1,
            FdKind::PipeWrite(id) if id < MAX_PIPES => ps[id].writers += 1,
            _ => {}
        }
    }
}

fn wake_pipe_waiters(pipe_id: usize, write_waiters: bool) {
    let s = sched();
    for i in 0..MAX_TASKS {
        if s.procs[i].state == ProcState::Blocked
            && s.procs[i].wait_pipe == pipe_id as i16
            && s.procs[i].wait_write == write_waiters
        {
            s.procs[i].state = ProcState::Ready;
            s.procs[i].wait_pipe = -1;
        }
    }
}

fn close_fd_kind(s: &mut Scheduler, idx: usize, fd: usize) -> isize {
    let kind = s.procs[idx].files[fd];
    s.procs[idx].files[fd] = EMPTY_FD;
    match kind {
        FdKind::Empty => -1,
        FdKind::File { .. } => 0,
        FdKind::PipeRead(id) if id < MAX_PIPES => {
            let p = &mut pipes()[id];
            p.readers = p.readers.saturating_sub(1);
            let readers_zero = p.readers == 0;
            let free = p.readers == 0 && p.writers == 0;
            if readers_zero {
                wake_pipe_waiters(id, true);
            }
            if free {
                pipes()[id] = EMPTY_PIPE;
            }
            0
        }
        FdKind::PipeWrite(id) if id < MAX_PIPES => {
            let p = &mut pipes()[id];
            p.writers = p.writers.saturating_sub(1);
            let writers_zero = p.writers == 0;
            let free = p.readers == 0 && p.writers == 0;
            if writers_zero {
                wake_pipe_waiters(id, false);
            }
            if free {
                pipes()[id] = EMPTY_PIPE;
            }
            0
        }
        _ => -1,
    }
}

fn close_all_fds(s: &mut Scheduler, idx: usize) {
    for fd in 3..MAX_FD {
        if !matches!(s.procs[idx].files[fd], FdKind::Empty) {
            let _ = close_fd_kind(s, idx, fd);
        }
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
        if matches!(s.procs[cur].files[fd], FdKind::Empty) {
            s.procs[cur].files[fd] = FdKind::File { info, offset: 0 };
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
    close_fd_kind(s, cur, fd)
}

/// Create a pipe and write its two fds to the user pointer.
pub fn pipe_current(frame: &mut TrapFrame, fds_ptr: usize) -> isize {
    let _ = frame;
    if !paging::is_user_writable(fds_ptr, 2 * core::mem::size_of::<usize>()) {
        return -1;
    }
    let s = sched();
    let cur = s.current;
    let mut rfds = None;
    let mut wfds = None;
    for fd in 3..MAX_FD {
        if matches!(s.procs[cur].files[fd], FdKind::Empty) {
            if rfds.is_none() {
                rfds = Some(fd);
            } else {
                wfds = Some(fd);
                break;
            }
        }
    }
    let (Some(rfd), Some(wfd)) = (rfds, wfds) else {
        return -1;
    };
    let ps = pipes();
    let Some(id) = ps.iter().position(|p| !p.used) else {
        return -1;
    };
    ps[id] = EMPTY_PIPE;
    ps[id].used = true;
    ps[id].readers = 1;
    ps[id].writers = 1;
    s.procs[cur].files[rfd] = FdKind::PipeRead(id);
    s.procs[cur].files[wfd] = FdKind::PipeWrite(id);
    unsafe {
        core::arch::asm!("csrs sstatus, {}", in(reg) (1usize << 18), options(nomem, nostack, preserves_flags));
        let out = fds_ptr as *mut usize;
        out.write(rfd);
        out.add(1).write(wfd);
    }
    0
}

fn block_on_pipe(frame: &mut TrapFrame, pipe_id: usize, write: bool) {
    let s = sched();
    let cur = s.current;
    s.procs[cur].frame = *frame;
    s.procs[cur].state = ProcState::Blocked;
    s.procs[cur].wait_pipe = pipe_id as i16;
    s.procs[cur].wait_write = write;
    s.procs[cur].wait_pid = 0;
    s.procs[cur].wait_ptr = 0;
    s.procs[cur].wait_is_tid = false;
    s.procs[cur].wait_sync = 0;
    match pick_next(s) {
        Some(next) => switch_to(s, next, frame),
        None => unsafe { trap::kernel_resume(0) },
    }
}

/// Read from a file/pipe fd into a validated user buffer slice.
pub fn read_fd_current(frame: &mut TrapFrame, fd: usize, buf: &mut [u8]) -> IoResult {
    if !(3..MAX_FD).contains(&fd) {
        return IoResult::Done(-1);
    }
    let s = sched();
    let cur = s.current;
    match s.procs[cur].files[fd] {
        FdKind::File { info, offset } => {
            let n = fs::read_at(&info, offset, buf);
            if let FdKind::File { offset: off, .. } = &mut s.procs[cur].files[fd] {
                *off += n;
            }
            IoResult::Done(n as isize)
        }
        FdKind::PipeRead(id) if id < MAX_PIPES => {
            let p = &mut pipes()[id];
            if p.count == 0 {
                if p.writers == 0 {
                    return IoResult::Done(0);
                }
                block_on_pipe(frame, id, false);
                return IoResult::Blocked;
            }
            let n = core::cmp::min(buf.len(), p.count);
            for i in 0..n {
                buf[i] = p.buf[p.read_pos];
                p.read_pos = (p.read_pos + 1) % PIPE_SIZE;
            }
            p.count -= n;
            wake_pipe_waiters(id, true);
            IoResult::Done(n as isize)
        }
        _ => IoResult::Done(-1),
    }
}

/// Write from a validated user buffer slice to a file/pipe fd.
pub fn write_fd_current(frame: &mut TrapFrame, fd: usize, buf: &[u8]) -> IoResult {
    if !(3..MAX_FD).contains(&fd) {
        return IoResult::Done(-1);
    }
    let s = sched();
    let cur = s.current;
    match s.procs[cur].files[fd] {
        FdKind::File { .. } => IoResult::Done(-1), // read-only rootfs
        FdKind::PipeWrite(id) if id < MAX_PIPES => {
            let p = &mut pipes()[id];
            if p.readers == 0 {
                return IoResult::Done(-1);
            }
            if p.count == PIPE_SIZE {
                block_on_pipe(frame, id, true);
                return IoResult::Blocked;
            }
            let space = PIPE_SIZE - p.count;
            let n = core::cmp::min(buf.len(), space);
            for i in 0..n {
                p.buf[p.write_pos] = buf[i];
                p.write_pos = (p.write_pos + 1) % PIPE_SIZE;
            }
            p.count += n;
            wake_pipe_waiters(id, false);
            IoResult::Done(n as isize)
        }
        _ => IoResult::Done(-1),
    }
}

// ------------------------- signals -------------------------

fn find_pid(s: &Scheduler, pid: usize) -> Option<usize> {
    for i in 0..MAX_TASKS {
        if s.procs[i].state != ProcState::Unused && s.procs[i].pid == pid {
            return Some(i);
        }
    }
    None
}

/// Send signal `sig` to process `pid`.
pub fn kill_current(pid: usize, sig: usize) -> isize {
    if !(1..NSIG).contains(&sig) {
        return -1;
    }
    let s = sched();
    let Some(idx) = find_pid(s, pid) else {
        return -1;
    };
    if s.procs[idx].state == ProcState::Zombie {
        return -1;
    }
    s.procs[idx].sig_pending |= 1u32 << sig;
    if s.procs[idx].state == ProcState::Blocked {
        s.procs[idx].state = ProcState::Ready;
        s.procs[idx].wait_pipe = -1;
        s.procs[idx].wait_pid = 0;
        s.procs[idx].wait_sync = 0;
    }
    0
}

/// Install/query a signal action for the current process.
pub fn sigaction_current(signum: usize, action_ptr: usize, old_ptr: usize) -> isize {
    if !(1..NSIG).contains(&signum) {
        return -1;
    }
    let s = sched();
    let cur = s.current;
    if old_ptr != 0 {
        if !paging::is_user_writable(old_ptr, 16) {
            return -1;
        }
        let old_handler = s.procs[cur].sig_actions[signum];
        unsafe {
            core::arch::asm!("csrs sstatus, {}", in(reg) (1usize << 18), options(nomem, nostack, preserves_flags));
            let out = old_ptr as *mut usize;
            out.write(old_handler);
            (out.add(1) as *mut u32).write(0);
        }
    }
    if action_ptr != 0 {
        if !paging::is_user_mapped_range(action_ptr, 16) {
            return -1;
        }
        let handler = unsafe { *((action_ptr) as *const usize) };
        s.procs[cur].sig_actions[signum] = handler;
    }
    0
}

/// Set the current signal mask.
pub fn sigprocmask_current(mask: usize) -> isize {
    let s = sched();
    let cur = s.current;
    s.procs[cur].sig_mask = mask as u32;
    0
}

/// Restore the trap frame saved before a user signal handler.
pub fn sigreturn_current(frame: &mut TrapFrame) -> bool {
    let s = sched();
    let cur = s.current;
    if s.procs[cur].sig_depth == 0 {
        return false;
    }
    s.procs[cur].sig_depth -= 1;
    let saved = s.procs[cur].sig_saved[s.procs[cur].sig_depth];
    *frame = saved.frame;
    s.procs[cur].sig_mask = saved.mask;
    true
}

/// Deliver one pending unmasked signal to the current process if possible.
pub fn deliver_signals(frame: &mut TrapFrame) {
    let s = sched();
    let cur = s.current;
    let pending = s.procs[cur].sig_pending & !s.procs[cur].sig_mask;
    if pending == 0 {
        return;
    }
    let sig = pending.trailing_zeros() as usize;
    s.procs[cur].sig_pending &= !(1u32 << sig);
    let handler = s.procs[cur].sig_actions[sig];
    if handler == 0 {
        // Default action: terminate the process.
        terminate_current(frame, -1);
        return;
    }
    if handler == 1 {
        return; // SIG_IGN
    }
    if s.procs[cur].sig_depth >= MAX_SIGDEPTH {
        return;
    }
    let depth = s.procs[cur].sig_depth;
    s.procs[cur].sig_saved[depth] = SignalSaved {
        frame: *frame,
        mask: s.procs[cur].sig_mask,
    };
    s.procs[cur].sig_depth += 1;
    s.procs[cur].sig_mask |= 1u32 << sig;
    frame.sepc = handler;
    frame.regs[10] = sig;
}

/// Return the current process id./// Create a new thread sharing the current address space.
pub fn thread_create_current(entry: usize, arg: usize) -> isize {
    let s = sched();
    let cur = s.current;
    let Some(slot) = alloc_slot(s) else {
        return -1;
    };
    let root = s.procs[cur].root;
    let tgid = s.procs[cur].tgid;
    let parent_pid = s.procs[cur].pid;
    let mut files = s.procs[cur].files;
    let actions = s.procs[cur].sig_actions;
    let mask = s.procs[cur].sig_mask;
    let stack_top = THREAD_STACK_REGION + (slot + 1) * THREAD_STACK_STRIDE - 16;
    for i in 0..THREAD_STACK_PAGES {
        let Some(frame) = pmm::alloc_frame() else {
            return -1;
        };
        let va = stack_top + 16 - (i + 1) * pmm::PAGE_SIZE;
        if !paging::map_user_page(root, va, frame, true, true, false) {
            return -1;
        }
    }
    paging::activate(root);
    let tid = s.next_pid;
    s.next_pid += 1;
    increment_pipe_refs(&files);
    let mut frame = TrapFrame::zero();
    frame.regs[2] = stack_top;
    frame.sepc = entry;
    frame.regs[10] = arg;
    frame.sstatus = trap::user_initial_sstatus();
    let _ = &mut files;
    s.procs[slot] = Process {
        frame,
        state: ProcState::Ready,
        pid: tid,
        parent: parent_pid,
        name: "thread",
        root,
        exit_code: 0,
        wait_pid: 0,
        wait_ptr: 0,
        wait_pipe: -1,
        wait_write: false,
        files,
        sig_actions: actions,
        sig_mask: mask,
        sig_pending: 0,
        sig_saved: [EMPTY_SIGNAL_SAVED; MAX_SIGDEPTH],
        sig_depth: 0,
        tgid,
        is_thread: true,
        wait_is_tid: false,
        wait_sync: 0,
        wait_sync_id: -1,
        wait_mutex_id: -1,
    };
    s.total += 1;
    crate::println!("[kernel] thread_create: tid {} in tgid {}", tid, tgid);
    tid as isize
}

/// Wait for a thread and return its exit code.
pub fn waittid_current(frame: &mut TrapFrame, tid: usize) {
    let s = sched();
    let cur = s.current;
    // Reap an already-zombie thread.
    for i in 0..MAX_TASKS {
        let p = &s.procs[i];
        if p.state == ProcState::Zombie && p.is_thread && p.pid == tid {
            let code = p.exit_code;
            let root = p.root;
            s.procs[i] = EMPTY_PROC;
            release_root_if_unused(s, root);
            frame.regs[10] = code as usize;
            frame.sepc += 4;
            return;
        }
    }
    let mut found = false;
    for i in 0..MAX_TASKS {
        let p = &s.procs[i];
        if p.state != ProcState::Unused && p.state != ProcState::Zombie && p.is_thread && p.pid == tid {
            found = true;
            break;
        }
    }
    if !found {
        frame.regs[10] = (-1isize) as usize;
        frame.sepc += 4;
        return;
    }
    frame.sepc += 4;
    s.procs[cur].wait_pid = tid as isize;
    s.procs[cur].wait_ptr = 0;
    s.procs[cur].wait_is_tid = true;
    s.procs[cur].wait_sync = 0;
    s.procs[cur].wait_pipe = -1;
    s.procs[cur].frame = *frame;
    s.procs[cur].state = ProcState::Blocked;
    match pick_next(s) {
        Some(next) => switch_to(s, next, frame),
        None => unsafe { trap::kernel_resume(0) },
    }
}

pub fn mutex_create_current(blocking: bool) -> isize {
    let sy = syncs();
    for i in 0..MAX_SYNC {
        if !sy.mutexes[i].used {
            sy.mutexes[i] = EMPTY_MUTEX;
            sy.mutexes[i].used = true;
            sy.mutexes[i].blocking = blocking;
            return i as isize;
        }
    }
    -1
}

pub fn mutex_lock_current(frame: &mut TrapFrame, id: usize) -> IoResult {
    if id >= MAX_SYNC || !syncs().mutexes[id].used {
        return IoResult::Done(-1);
    }
    let s = sched();
    let cur = s.current;
    let tid = s.procs[cur].pid;
    {
        let m = &mut syncs().mutexes[id];
        if !m.locked {
            m.locked = true;
            m.owner = tid;
            return IoResult::Done(0);
        }
    }
    s.procs[cur].frame = *frame;
    s.procs[cur].state = ProcState::Blocked;
    s.procs[cur].wait_sync = 1;
    s.procs[cur].wait_sync_id = id as i16;
    s.procs[cur].wait_pid = 0;
    s.procs[cur].wait_pipe = -1;
    match pick_next(s) {
        Some(next) => switch_to(s, next, frame),
        None => unsafe { trap::kernel_resume(0) },
    }
    IoResult::Blocked
}

fn wake_mutex_waiters(id: usize) {
    let s = sched();
    // Prefer a waiter that was signaled by a condvar and needs the mutex
    // transferred directly (its syscall already returned).
    for i in 0..MAX_TASKS {
        if s.procs[i].state == ProcState::Blocked
            && s.procs[i].wait_sync == 4
            && s.procs[i].wait_mutex_id == id as i16
        {
            let owner = s.procs[i].pid;
            let m = &mut syncs().mutexes[id];
            m.locked = true;
            m.owner = owner;
            s.procs[i].wait_sync = 0;
            s.procs[i].state = ProcState::Ready;
            return;
        }
    }
    // Otherwise make the mutex free and wake one retrying locker.
    let m = &mut syncs().mutexes[id];
    m.locked = false;
    m.owner = 0;
    for i in 0..MAX_TASKS {
        if s.procs[i].state == ProcState::Blocked
            && s.procs[i].wait_sync == 1
            && s.procs[i].wait_sync_id == id as i16
        {
            s.procs[i].wait_sync = 0;
            s.procs[i].state = ProcState::Ready;
            return;
        }
    }
}

pub fn mutex_unlock_current(id: usize) -> isize {
    if id >= MAX_SYNC || !syncs().mutexes[id].used {
        return -1;
    }
    let s = sched();
    let tid = s.procs[s.current].pid;
    let m = &syncs().mutexes[id];
    if !m.locked || m.owner != tid {
        return -1;
    }
    wake_mutex_waiters(id);
    0
}

pub fn sem_create_current(initial: usize) -> isize {
    let sy = syncs();
    for i in 0..MAX_SYNC {
        if !sy.sems[i].used {
            sy.sems[i] = EMPTY_SEM;
            sy.sems[i].used = true;
            sy.sems[i].count = initial;
            return i as isize;
        }
    }
    -1
}

pub fn sem_up_current(id: usize) -> isize {
    if id >= MAX_SYNC || !syncs().sems[id].used {
        return -1;
    }
    syncs().sems[id].count += 1;
    let s = sched();
    for i in 0..MAX_TASKS {
        if s.procs[i].state == ProcState::Blocked
            && s.procs[i].wait_sync == 2
            && s.procs[i].wait_sync_id == id as i16
        {
            s.procs[i].wait_sync = 0;
            s.procs[i].state = ProcState::Ready;
            break;
        }
    }
    0
}

pub fn sem_down_current(frame: &mut TrapFrame, id: usize) -> IoResult {
    if id >= MAX_SYNC || !syncs().sems[id].used {
        return IoResult::Done(-1);
    }
    if syncs().sems[id].count > 0 {
        syncs().sems[id].count -= 1;
        return IoResult::Done(0);
    }
    let s = sched();
    let cur = s.current;
    s.procs[cur].frame = *frame;
    s.procs[cur].state = ProcState::Blocked;
    s.procs[cur].wait_sync = 2;
    s.procs[cur].wait_sync_id = id as i16;
    s.procs[cur].wait_pid = 0;
    s.procs[cur].wait_pipe = -1;
    match pick_next(s) {
        Some(next) => switch_to(s, next, frame),
        None => unsafe { trap::kernel_resume(0) },
    }
    IoResult::Blocked
}

pub fn condvar_create_current() -> isize {
    let sy = syncs();
    for i in 0..MAX_SYNC {
        if !sy.conds[i].used {
            sy.conds[i] = EMPTY_COND;
            sy.conds[i].used = true;
            return i as isize;
        }
    }
    -1
}

pub fn condvar_signal_current(id: usize) -> isize {
    if id >= MAX_SYNC || !syncs().conds[id].used {
        return -1;
    }
    let s = sched();
    for i in 0..MAX_TASKS {
        if s.procs[i].state == ProcState::Blocked
            && s.procs[i].wait_sync == 3
            && s.procs[i].wait_sync_id == id as i16
        {
            let mid = s.procs[i].wait_mutex_id;
            if mid >= 0 && (mid as usize) < MAX_SYNC && syncs().mutexes[mid as usize].used {
                let m = &mut syncs().mutexes[mid as usize];
                if !m.locked {
                    m.locked = true;
                    m.owner = s.procs[i].pid;
                    s.procs[i].wait_sync = 0;
                    s.procs[i].state = ProcState::Ready;
                } else {
                    s.procs[i].wait_sync = 4;
                }
            }
            break;
        }
    }
    0
}

pub fn condvar_wait_current(frame: &mut TrapFrame, cond_id: usize, mutex_id: usize) -> IoResult {
    if cond_id >= MAX_SYNC || mutex_id >= MAX_SYNC || !syncs().conds[cond_id].used || !syncs().mutexes[mutex_id].used {
        return IoResult::Done(-1);
    }
    let s = sched();
    let cur = s.current;
    let tid = s.procs[cur].pid;
    {
        let m = &syncs().mutexes[mutex_id];
        if !m.locked || m.owner != tid {
            return IoResult::Done(-1);
        }
    }
    // Release the mutex and wake waiters before blocking on the condvar.
    wake_mutex_waiters(mutex_id);
    frame.sepc += 4;
    frame.regs[10] = 0;
    s.procs[cur].frame = *frame;
    s.procs[cur].state = ProcState::Blocked;
    s.procs[cur].wait_sync = 3;
    s.procs[cur].wait_sync_id = cond_id as i16;
    s.procs[cur].wait_mutex_id = mutex_id as i16;
    s.procs[cur].wait_pid = 0;
    s.procs[cur].wait_pipe = -1;
    match pick_next(s) {
        Some(next) => switch_to(s, next, frame),
        None => unsafe { trap::kernel_resume(0) },
    }
    IoResult::Blocked
}

/// Return the current process (thread group) id./// Return the current process (thread group) id.
pub fn current_pid() -> usize {
    let s = sched();
    s.procs[s.current].tgid
}

/// Return the current thread id.
pub fn current_tid() -> usize {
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
        wait_pipe: -1,
        wait_write: false,
        files: [EMPTY_FD; MAX_FD],
        sig_actions: [0; NSIG],
        sig_mask: 0,
        sig_pending: 0,
        sig_saved: [EMPTY_SIGNAL_SAVED; MAX_SIGDEPTH],
        sig_depth: 0,
        tgid: 1,
        is_thread: false,
        wait_is_tid: false,
        wait_sync: 0,
        wait_sync_id: -1,
        wait_mutex_id: -1,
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
