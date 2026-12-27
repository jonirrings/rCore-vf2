//! User-mode entry, trap entry and minimal lab1 system calls.

use core::arch::{asm, global_asm};

/// Saved user register state, matching the layout in `trap_entry`.
#[repr(C)]
pub struct TrapFrame {
    /// x0..x31; slot 2 holds the user stack pointer.
    pub regs: [usize; 32],
    /// Supervisor exception program counter.
    pub sepc: usize,
    /// Supervisor status register.
    pub sstatus: usize,
}

const SYSCALL_WRITE: usize = 64;
const SYSCALL_EXIT: usize = 93;

const USER_APP_BASE: usize = 0x8040_0000;
const USER_STACK_TOP: usize = 0x8080_0000;
const USER_MAX_SIZE: usize = USER_STACK_TOP - USER_APP_BASE - 0x10000;

static USER_APP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hello.bin"));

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
    fn trap_stack_top();
}

fn setup_trap_vector() {
    let entry = trap_entry as *const () as usize;
    unsafe {
        asm!(
            "csrw stvec, {entry}",
            entry = in(reg) entry,
            options(nomem, nostack, preserves_flags)
        );
    }
}

fn enter_user(entry: usize, stack_top: usize) -> ! {
    unsafe {
        asm!(
            "csrw sepc, {entry}",
            "csrw sscratch, {trap_stack}",
            // Clear SPP, SPIE and SIE: sret enters U-mode with interrupts off.
            "li t0, 0x122",
            "csrc sstatus, t0",
            "mv sp, {user_sp}",
            "sret",
            entry = in(reg) entry,
            user_sp = in(reg) stack_top,
            trap_stack = in(reg) trap_stack_top as *const () as usize,
            options(noreturn)
        );
    }
}

/// Copy the embedded user program to its fixed address and enter U-mode.
pub fn run_user_app() -> ! {
    let len = USER_APP.len();
    if len > USER_MAX_SIZE {
        crate::println!(
            "[kernel] user app too large: {:#x} > {:#x}",
            len,
            USER_MAX_SIZE
        );
        crate::sbi::shutdown();
    }
    crate::println!(
        "[kernel] loading user app: {:#x} bytes at {:#x}, stack top {:#x}",
        len,
        USER_APP_BASE,
        USER_STACK_TOP
    );
    unsafe {
        core::ptr::copy_nonoverlapping(USER_APP.as_ptr(), USER_APP_BASE as *mut u8, len);
        asm!("fence.i", options(nostack, preserves_flags));
    }
    setup_trap_vector();
    enter_user(USER_APP_BASE, USER_STACK_TOP);
}

fn handle_syscall(frame: &mut TrapFrame) {
    let id = frame.regs[17]; // a7
    let a0 = frame.regs[10];
    let a1 = frame.regs[11];
    let a2 = frame.regs[12];
    match id {
        SYSCALL_WRITE => {
            let ptr = a1;
            let len = a2;
            let valid = ptr >= USER_APP_BASE
                && ptr
                    .checked_add(len)
                    .map(|end| end <= USER_STACK_TOP)
                    .unwrap_or(false);
            if !valid {
                crate::println!(
                    "[kernel] invalid write buffer ptr={:#x} len={:#x}",
                    ptr,
                    len
                );
                frame.regs[10] = (-1isize) as usize;
                return;
            }
            let bytes = unsafe { core::slice::from_raw_parts(ptr as *const u8, len) };
            for &b in bytes {
                crate::sbi::console_putchar(b as usize);
            }
            let _ = a0; // fd is accepted for fd 1/2 in this minimal lab
            frame.regs[10] = len;
            frame.sepc += 4;
        }
        SYSCALL_EXIT => {
            crate::println!("[kernel] user app exited with code {}", a0 as i32);
            crate::sbi::shutdown();
        }
        other => {
            crate::println!("[kernel] unsupported syscall {}", other);
            frame.regs[10] = (-2isize) as usize;
            frame.sepc += 4;
        }
    }
}

#[no_mangle]
extern "C" fn trap_handler(frame: &mut TrapFrame, scause: usize, stval: usize) {
    let interrupt = (scause >> 63) != 0;
    let code = scause & !(1usize << 63);
    if !interrupt && code == 8 {
        handle_syscall(frame);
        return;
    }
    crate::println!(
        "[kernel] unhandled trap: interrupt={} code={} stval={:#x} sepc={:#x}",
        interrupt,
        code,
        stval,
        frame.sepc
    );
    crate::sbi::shutdown();
}
