    .section .text.entry
    .globl _start
_start:
    # Firmware passes a0 = hartid, a1 = DTB address.
    # Keep both registers intact for rust_main(hart_id, dtb_addr).
    la sp, boot_stack_top
    call rust_main

    .section .bss.stack
    .balign 16
    .globl boot_stack_lower_bound
boot_stack_lower_bound:
    .space 4096 * 16
    .balign 16
    .globl boot_stack_top
boot_stack_top:
