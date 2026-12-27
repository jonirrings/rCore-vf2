# QEMU GDB 调试

## 准备

- 使用带调试符号的 `images/kernel.elf`（构建配置已包含 `debug = 2`）。
- 安装 `gdb-multiarch`（Ubuntu 默认 `gdb` 不支持 RISC-V）。
- QEMU 启动参数已包含 `-s -S`（`cargo xtask debug` 自动加上）。

## 连接

终端 1：

```sh
cargo xtask debug
```

终端 2（仓库根目录）：

```sh
gdb-multiarch -q -x debug/gdb/qemu.gdb
```

等价手动命令：

```sh
gdb-multiarch -q images/kernel.elf \
  -ex 'set architecture riscv:rv64' \
  -ex 'target remote :1234'
```

常用操作：

```gdb
b *0x80200000        # 内核入口
b rust_main
b trap_handler
c                    # 继续
si / ni              # 单步
info registers
p/x $satp
p/x $sstatus
p/x $scause
x/8i $pc
monitor info registers
monitor info mem
```

QEMU monitor 也可以在 GDB 里通过 `monitor` 调用；需要更完整的设备信息时可以手动加 `-monitor telnet:127.0.0.1:4444,server,nowait`。

## 地址与页表

- 内核链接在 `0x80200000` 并采用恒等映射，内核符号地址可直接使用。
- 打开 Sv39 后，GDB 看到的是当前 hart 的虚拟地址；访问用户页或切换 `satp` 时注意：
  - 确认当前停在哪个任务、`satp` 指向哪个页表根。
  - 需要看物理内存时可在 QEMU monitor 使用 `xp` 或 `pmemsave`。
  - 用户虚拟地址到物理地址需要根据页表遍历；可在 `debug/` 下补充 GDB Python 脚本或内核调试辅助函数。
- 发送 SBI 调用时，在 `ecall` 前后检查 `a0`–`a7` 和返回值，配合 `sbi_call` 的符号断点。

## 常见问题

- 连接不上：确认 QEMU 还在等待，没被其他进程占用 1234 端口。
- 断点不生效：检查加载的是 `kernel.elf` 而不是 `kernel.bin`，并确认地址与当前阶段一致。
- `-S` 卡住不输出是正常的，需要 GDB `continue`。
- 关掉 QEMU 后在 GDB 里执行 `quit`，避免残留连接状态。
