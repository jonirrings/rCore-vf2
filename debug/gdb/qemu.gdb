# Connect GDB to QEMU started by `cargo xtask debug`.
# Run from the repository root:
#   gdb-multiarch -q -x debug/gdb/qemu.gdb
# Ubuntu default gdb may not support riscv:rv64; install gdb-multiarch.

set pagination off
set confirm off
set architecture riscv:rv64
file images/kernel.elf
target remote :1234

# Stop at the kernel entry with the CPU still in reset state.
break *0x80200000
break rust_main
continue
