//! User-mode trap entry, task context restore and lab3 system calls.

use core::arch::{asm, global_asm};

use crate::paging;
use crate::platform::timer;
use crate::scheduler;

/// Saved user register state, matching the layout in `trap_entry`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TrapFrame {
    /// x0..x31; slot 2 holds the user stack pointer.
    pub regs: [usize; 32],
    /// Supervisor exception program counter.
    pub sepc: usize,
    /// Supervisor status register.
    pub sstatus: usize,
}

impl TrapFrame {
    /// All-zero trap frame.
    pub const fn zero() -> Self {
        Self {
            regs: [0; 32],
            sepc: 0,
            sstatus: 0,
        }
    }
}

const SYSCALL_OPENAT: usize = 56;
const SYSCALL_CLOSE: usize = 57;
const SYSCALL_PIPE: usize = 59;
const SYSCALL_READ: usize = 63;
const SYSCALL_WRITE: usize = 64;
const SYSCALL_EXIT: usize = 93;
const SYSCALL_YIELD: usize = 124;
const SYSCALL_GETTIMEOFDAY: usize = 169;
const SYSCALL_GETPID: usize = 172;
const SYSCALL_GETTID: usize = 178;
const SYSCALL_FORK: usize = 220;
const SYSCALL_EXEC: usize = 221;
const SYSCALL_WAITPID: usize = 260;
const SYSCALL_KILL: usize = 129;
const SYSCALL_SIGACTION: usize = 134;
const SYSCALL_SIGPROCMASK: usize = 135;
const SYSCALL_SIGRETURN: usize = 139;
const SYSCALL_THREAD_CREATE: usize = 460;
const SYSCALL_WAITTID: usize = 462;
const SYSCALL_MUTEX_CREATE: usize = 463;
const SYSCALL_MUTEX_LOCK: usize = 464;
const SYSCALL_MUTEX_UNLOCK: usize = 466;
const SYSCALL_SEM_CREATE: usize = 467;
const SYSCALL_SEM_UP: usize = 468;
const SYSCALL_DEADLOCK_DETECT: usize = 469;
const SYSCALL_SEM_DOWN: usize = 470;
const SYSCALL_COND_CREATE: usize = 471;
const SYSCALL_COND_SIGNAL: usize = 472;
const SYSCALL_COND_WAIT: usize = 473;
const SYSCALL_LIST: usize = 500;

global_asm!(r#"
.section .text
.align 4
.global trap_entry
trap_entry:
    csrrw sp, sscratch, sp
    addi sp, sp, -272
    sd x0, 0(sp)
    sd x1, 8(sp)
    sd x3, 24(sp)
    sd x4, 32(sp)
    sd x5, 40(sp)
    sd x6, 48(sp)
    sd x7, 56(sp)
    sd x8, 64(sp)
    sd x9, 72(sp)
    sd x10, 80(sp)
    sd x11, 88(sp)
    sd x12, 96(sp)
    sd x13, 104(sp)
    sd x14, 112(sp)
    sd x15, 120(sp)
    sd x16, 128(sp)
    sd x17, 136(sp)
    sd x18, 144(sp)
    sd x19, 152(sp)
    sd x20, 160(sp)
    sd x21, 168(sp)
    sd x22, 176(sp)
    sd x23, 184(sp)
    sd x24, 192(sp)
    sd x25, 200(sp)
    sd x26, 208(sp)
    sd x27, 216(sp)
    sd x28, 224(sp)
    sd x29, 232(sp)
    sd x30, 240(sp)
    sd x31, 248(sp)
    csrr t0, sscratch
    sd t0, 16(sp)
    csrr t0, sepc
    sd t0, 256(sp)
    csrr t0, sstatus
    sd t0, 264(sp)
    mv a0, sp
    csrr a1, scause
    csrr a2, stval
    call trap_handler
    ld t0, 256(sp)
    csrw sepc, t0
    ld t0, 264(sp)
    csrw sstatus, t0
    mv t0, sp
    addi t0, t0, 272
    csrw sscratch, t0
    ld x1, 8(sp)
    ld x3, 24(sp)
    ld x4, 32(sp)
    ld x5, 40(sp)
    ld x6, 48(sp)
    ld x7, 56(sp)
    ld x8, 64(sp)
    ld x9, 72(sp)
    ld x10, 80(sp)
    ld x11, 88(sp)
    ld x12, 96(sp)
    ld x13, 104(sp)
    ld x14, 112(sp)
    ld x15, 120(sp)
    ld x16, 128(sp)
    ld x17, 136(sp)
    ld x18, 144(sp)
    ld x19, 152(sp)
    ld x20, 160(sp)
    ld x21, 168(sp)
    ld x22, 176(sp)
    ld x23, 184(sp)
    ld x24, 192(sp)
    ld x25, 200(sp)
    ld x26, 208(sp)
    ld x27, 216(sp)
    ld x28, 224(sp)
    ld x29, 232(sp)
    ld x30, 240(sp)
    ld x31, 248(sp)
    ld sp, 16(sp)
    sret

.align 4
.global trap_restore_from
trap_restore_from:
    # a0 = TrapFrame pointer for the task to enter.
    ld t0, 256(a0)
    csrw sepc, t0
    ld t0, 264(a0)
    csrw sstatus, t0
    la t1, trap_stack_top
    csrw sscratch, t1
    ld x1, 8(a0)
    ld x2, 16(a0)
    ld x3, 24(a0)
    ld x4, 32(a0)
    ld x5, 40(a0)
    ld x6, 48(a0)
    ld x7, 56(a0)
    ld x8, 64(a0)
    ld x9, 72(a0)
    ld x11, 88(a0)
    ld x12, 96(a0)
    ld x13, 104(a0)
    ld x14, 112(a0)
    ld x15, 120(a0)
    ld x16, 128(a0)
    ld x17, 136(a0)
    ld x18, 144(a0)
    ld x19, 152(a0)
    ld x20, 160(a0)
    ld x21, 168(a0)
    ld x22, 176(a0)
    ld x23, 184(a0)
    ld x24, 192(a0)
    ld x25, 200(a0)
    ld x26, 208(a0)
    ld x27, 216(a0)
    ld x28, 224(a0)
    ld x29, 232(a0)
    ld x30, 240(a0)
    ld x31, 248(a0)
    ld x10, 80(a0)
    sret

.global kernel_enter_task
kernel_enter_task:
    # a0 = first TrapFrame pointer. Save kernel continuation context.
    la t0, KERNEL_CTX
    sd ra, 0(t0)
    sd sp, 8(t0)
    sd s0, 16(t0)
    sd s1, 24(t0)
    sd s2, 32(t0)
    sd s3, 40(t0)
    sd s4, 48(t0)
    sd s5, 56(t0)
    sd s6, 64(t0)
    sd s7, 72(t0)
    sd s8, 80(t0)
    sd s9, 88(t0)
    sd s10, 96(t0)
    sd s11, 104(t0)
    j trap_restore_from

.global kernel_resume_from_user
kernel_resume_from_user:
    # a0 = result returned to the Rust caller of kernel_enter_task.
    la t0, KERNEL_CTX
    ld ra, 0(t0)
    ld sp, 8(t0)
    ld s0, 16(t0)
    ld s1, 24(t0)
    ld s2, 32(t0)
    ld s3, 40(t0)
    ld s4, 48(t0)
    ld s5, 56(t0)
    ld s6, 64(t0)
    ld s7, 72(t0)
    ld s8, 80(t0)
    ld s9, 88(t0)
    ld s10, 96(t0)
    ld s11, 104(t0)
    la t1, trap_stack_top
    csrw sscratch, t1
    ret

.section .bss.stack
.balign 16
.global trap_stack_lower_bound
trap_stack_lower_bound:
    .space 4096 * 16
.balign 16
.global trap_stack_top
trap_stack_top:
"#);

extern "C" {
    fn trap_entry();
    fn kernel_enter_task(frame: *const TrapFrame) -> usize;
    fn kernel_resume_from_user(code: usize) -> !;
}

#[no_mangle]
static mut KERNEL_CTX: [usize; 14] = [0; 14];

/// sstatus value for a freshly created user task (SPP=0, SPIE=1, SIE=0).
pub fn user_initial_sstatus() -> usize {
    let mut sstatus: usize;
    unsafe {
        asm!("csrr {}, sstatus", out(reg) sstatus, options(nomem, nostack, preserves_flags));
    }
    // SPP=0, SPIE=1, SIE=0, SUM=1 (allow kernel access to user pages during syscalls).
    (sstatus & !((1usize << 8) | (1usize << 5) | (1usize << 1) | (1usize << 18)))
        | (1usize << 5)
        | (1usize << 18)
}

/// Enter the scheduler and run until all tasks finish.
pub fn run_tasks(first_frame: *const TrapFrame) {
    setup_trap_vector();
    timer::set_next_trigger();
    let _ = unsafe { kernel_enter_task(first_frame) };
}

fn setup_trap_vector() {
    let entry = trap_entry as *const () as usize;
    unsafe {
        asm!(
            "csrw stvec, {entry}",
            "csrs sie, {stie}",
            entry = in(reg) entry,
            stie = in(reg) (1usize << 5),
            options(nomem, nostack, preserves_flags)
        );
    }
}

/// Resume the kernel after all tasks have exited.
pub unsafe fn kernel_resume(code: usize) -> ! {
    kernel_resume_from_user(code)
}

fn read_user_cstr(ptr: usize, buf: &mut [u8]) -> Option<usize> {
    let mut len = 0usize;
    loop {
        if len >= buf.len() - 1 || !paging::is_user_mapped(ptr + len) {
            return None;
        }
        let b = unsafe { *((ptr + len) as *const u8) };
        if b == 0 {
            return Some(len);
        }
        buf[len] = b;
        len += 1;
    }
}

fn handle_syscall(frame: &mut TrapFrame) {
    let id = frame.regs[17]; // a7
    let a0 = frame.regs[10];
    let a1 = frame.regs[11];
    let a2 = frame.regs[12];
    match id {
        SYSCALL_READ => {
            if a2 == 0 || !paging::is_user_writable(a1, a2) {
                frame.regs[10] = (-1isize) as usize;
                frame.sepc += 4;
            } else if a0 == 0 {
                if let Some(c) = crate::sbi::console_getchar() {
                    unsafe { (a1 as *mut u8).write_volatile(c) };
                    frame.regs[10] = 1;
                } else {
                    frame.regs[10] = 0;
                }
                frame.sepc += 4;
            } else {
                let buf = unsafe { core::slice::from_raw_parts_mut(a1 as *mut u8, a2) };
                match scheduler::read_fd_current(frame, a0, buf) {
                    scheduler::IoResult::Done(n) => {
                        frame.regs[10] = n as usize;
                        frame.sepc += 4;
                    }
                    scheduler::IoResult::Blocked => return,
                }
            }
        }
        SYSCALL_OPENAT => {
            let mut path = [0u8; 64];
            if let Some(len) = read_user_cstr(a0, &mut path) {
                if let Ok(name) = core::str::from_utf8(&path[..len]) {
                    frame.regs[10] = scheduler::open_current(name, a1) as usize;
                } else {
                    frame.regs[10] = (-1isize) as usize;
                }
            } else {
                frame.regs[10] = (-1isize) as usize;
            }
            frame.sepc += 4;
        }
        SYSCALL_CLOSE => {
            frame.regs[10] = scheduler::close_current(a0) as usize;
            frame.sepc += 4;
        }
        SYSCALL_PIPE => {
            frame.regs[10] = scheduler::pipe_current(frame, a0) as usize;
            frame.sepc += 4;
        }
        SYSCALL_KILL => {
            frame.regs[10] = scheduler::kill_current(a0, a1) as usize;
            frame.sepc += 4;
        }
        SYSCALL_SIGACTION => {
            frame.regs[10] = scheduler::sigaction_current(a0, a1, a2) as usize;
            frame.sepc += 4;
        }
        SYSCALL_SIGPROCMASK => {
            frame.regs[10] = scheduler::sigprocmask_current(a0) as usize;
            frame.sepc += 4;
        }
        SYSCALL_SIGRETURN => {
            if !scheduler::sigreturn_current(frame) {
                frame.regs[10] = (-1isize) as usize;
                frame.sepc += 4;
            }
        }
        SYSCALL_LIST => {
            if !paging::is_user_writable(a0, a1) {
                frame.regs[10] = (-1isize) as usize;
            } else {
                let buf = unsafe { core::slice::from_raw_parts_mut(a0 as *mut u8, a1) };
                frame.regs[10] = crate::fs::list_names(buf);
            }
            frame.sepc += 4;
        }
        SYSCALL_WRITE => {
            if a0 == 1 || a0 == 2 {
                if !paging::is_user_mapped_range(a1, a2) {
                    crate::println!(
                        "[kernel] invalid write buffer ptr={:#x} len={:#x}",
                        a1,
                        a2
                    );
                    frame.regs[10] = (-1isize) as usize;
                } else {
                    let bytes = unsafe { core::slice::from_raw_parts(a1 as *const u8, a2) };
                    for &b in bytes {
                        crate::sbi::console_putchar(b as usize);
                    }
                    frame.regs[10] = a2;
                }
                frame.sepc += 4;
            } else {
                if !paging::is_user_mapped_range(a1, a2) {
                    frame.regs[10] = (-1isize) as usize;
                    frame.sepc += 4;
                } else {
                    let bytes = unsafe { core::slice::from_raw_parts(a1 as *const u8, a2) };
                    match scheduler::write_fd_current(frame, a0, bytes) {
                        scheduler::IoResult::Done(n) => {
                            frame.regs[10] = n as usize;
                            frame.sepc += 4;
                        }
                        scheduler::IoResult::Blocked => return,
                    }
                }
            }
        }
        SYSCALL_EXIT => {
            scheduler::exit_current(frame, a0 as i32);
        }
        SYSCALL_YIELD => {
            frame.sepc += 4;
            scheduler::schedule(frame);
        }
        SYSCALL_GETPID => {
            frame.regs[10] = scheduler::current_pid();
            frame.sepc += 4;
        }
        SYSCALL_GETTID => {
            frame.regs[10] = scheduler::current_tid();
            frame.sepc += 4;
        }
        SYSCALL_THREAD_CREATE => {
            frame.regs[10] = scheduler::thread_create_current(a0, a1) as usize;
            frame.sepc += 4;
        }
        SYSCALL_WAITTID => {
            scheduler::waittid_current(frame, a0);
            return;
        }
        SYSCALL_MUTEX_CREATE => {
            frame.regs[10] = scheduler::mutex_create_current(a0 != 0) as usize;
            frame.sepc += 4;
        }
        SYSCALL_MUTEX_LOCK => match scheduler::mutex_lock_current(frame, a0) {
            scheduler::IoResult::Done(n) => {
                frame.regs[10] = n as usize;
                frame.sepc += 4;
            }
            scheduler::IoResult::Blocked => return,
        },
        SYSCALL_MUTEX_UNLOCK => {
            frame.regs[10] = scheduler::mutex_unlock_current(a0) as usize;
            frame.sepc += 4;
        }
        SYSCALL_SEM_CREATE => {
            frame.regs[10] = scheduler::sem_create_current(a0) as usize;
            frame.sepc += 4;
        }
        SYSCALL_SEM_UP => {
            frame.regs[10] = scheduler::sem_up_current(a0) as usize;
            frame.sepc += 4;
        }
        SYSCALL_SEM_DOWN => match scheduler::sem_down_current(frame, a0) {
            scheduler::IoResult::Done(n) => {
                frame.regs[10] = n as usize;
                frame.sepc += 4;
            }
            scheduler::IoResult::Blocked => return,
        },
        SYSCALL_DEADLOCK_DETECT => {
            frame.regs[10] = 0;
            frame.sepc += 4;
        }
        SYSCALL_COND_CREATE => {
            frame.regs[10] = scheduler::condvar_create_current() as usize;
            frame.sepc += 4;
        }
        SYSCALL_COND_SIGNAL => {
            frame.regs[10] = scheduler::condvar_signal_current(a0) as usize;
            frame.sepc += 4;
        }
        SYSCALL_COND_WAIT => match scheduler::condvar_wait_current(frame, a0, a1) {
            scheduler::IoResult::Done(n) => {
                frame.regs[10] = n as usize;
                frame.sepc += 4;
            }
            scheduler::IoResult::Blocked => return,
        },
        SYSCALL_FORK => {
            scheduler::fork_current(frame);
        }
        SYSCALL_EXEC => {
            let mut path = [0u8; 64];
            if let Some(len) = read_user_cstr(a0, &mut path) {
                if let Ok(name) = core::str::from_utf8(&path[..len]) {
                    scheduler::exec_current(frame, name);
                    return;
                }
            }
            frame.regs[10] = (-1isize) as usize;
            frame.sepc += 4;
        }
        SYSCALL_WAITPID => {
            scheduler::wait_current(frame, a0 as isize, a1);
        }
        SYSCALL_GETTIMEOFDAY => {
            if !paging::is_user_writable(a0, 2 * core::mem::size_of::<usize>()) {
                frame.regs[10] = (-1isize) as usize;
            } else {
                let (sec, usec) = timer::ticks_to_time(timer::current_ticks());
                let out = a0 as *mut usize;
                unsafe {
                    out.write(sec);
                    out.add(1).write(usec);
                }
                frame.regs[10] = 0;
            }
            frame.sepc += 4;
        }
        other => {
            crate::println!("[kernel] unsupported syscall {}", other);
            frame.regs[10] = (-2isize) as usize;
            frame.sepc += 4;
        }
    }
}

/// Human-readable exception cause name.
pub fn cause_name(code: usize) -> &'static str {
    match code {
        0 => "instruction address misaligned",
        1 => "instruction access fault",
        2 => "illegal instruction",
        3 => "breakpoint",
        4 => "load address misaligned",
        5 => "load access fault",
        6 => "store/AMO address misaligned",
        7 => "store/AMO access fault",
        8 => "environment call from U-mode",
        9 => "environment call from S-mode",
        12 => "instruction page fault",
        13 => "load page fault",
        15 => "store/AMO page fault",
        _ => "unknown exception",
    }
}

#[no_mangle]
extern "C" fn trap_handler(frame: &mut TrapFrame, scause: usize, stval: usize) {
    let interrupt = (scause >> 63) != 0;
    let code = scause & !(1usize << 63);

    if interrupt && code == 5 {
        // Supervisor timer interrupt: re-arm and preempt.
        timer::set_next_trigger();
        scheduler::schedule(frame);
        scheduler::deliver_signals(frame);
        return;
    }
    if !interrupt && code == 8 {
        handle_syscall(frame);
        scheduler::deliver_signals(frame);
        return;
    }

    let from_user = (frame.sstatus & (1usize << 8)) == 0;
    if from_user && !interrupt {
        scheduler::fault_current(frame, scause, stval);
        return;
    }

    crate::println!(
        "[kernel] kernel panic: interrupt={} {} (code={}), stval={:#x}, sepc={:#x}",
        interrupt,
        cause_name(code),
        code,
        stval,
        frame.sepc
    );
    crate::sbi::shutdown();
}
