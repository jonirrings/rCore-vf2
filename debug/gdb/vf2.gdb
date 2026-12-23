# Connect GDB to VF2 through OpenOCD (once FT2232H setup is confirmed).
# Run from the repository root:
#   gdb -q -x debug/gdb/vf2.gdb
#
# Do not connect before confirming pinout, voltage and work-area in
# docs/debug/vf2-jtag.md.

set pagination off
set confirm off
set architecture riscv:rv64
file images/kernel.elf
target extended-remote :3333

# Hardware breakpoint: OpenOCD/JTAG reads physical memory, and the kernel
# uses an identity mapping at 0x80200000.
monitor halt
hbreak *0x80200000
continue
