# 调试总览

不同阶段用不同工具，先保证串口可见，再上 JTAG。

| 工具 | 用途 | 阶段 |
|---|---|---|
| `cargo xtask run` | QEMU 正常启动，看串口输出 | 始终 |
| QEMU + GDB | 断点、单步、看寄存器/CSR/页表 | QEMU 所有章节 |
| QEMU monitor / trace | 看设备树、寄存器、异常和指令流 | QEMU 疑难问题 |
| USB-TTL 串口 | VF2 U-Boot 和内核日志、交互 | VF2 |
| FT2232H + OpenOCD + GDB | VF2 halt、单步、内存、早期启动 | VF2（到货后） |

## QEMU GDB

```sh
# 终端 1：启动 QEMU 并等待 GDB
cargo xtask debug

# 终端 2：连接 GDB
gdb-multiarch -q -x debug/gdb/qemu.gdb
```

QEMU 串口输出继续出现在终端 1，GDB 在终端 2。端口默认 `:1234`。

命令行 GDB/LLDB、Zed 和 RustRover 的操作对照见 [debug/ide-debugging.md](debug/ide-debugging.md)。

建议在每个实验阶段验证以下断点：

- `_start`（`0x80200000`）
- `rust_main`
- 陷入入口、系统调用分发
- 缺页异常、页表切换
- 定时器中断和调度入口

## QEMU monitor 与 trace

需要时可以手动启动 QEMU 增加：

```sh
-monitor telnet:127.0.0.1:4444,server,nowait
```

或短时间记录异常：

```sh
-d int,guest_errors -D /tmp/qemu.log
```

日志量很大，只用于定位异常，不要长期开启。

## VF2 串口

- USB-TTL 3.3V，UART0，115200 8N1，共地，TX/RX 交叉。
- 上电先在串口看到 U-Boot，再按提示中断到命令行。
- 串口是主通道；JTAG 出问题时至少还能看启动日志和恢复。

## VF2 JTAG

FT2232H 到货前先确认：

1. VF2 v1.3B 原理图和 40-pin 排针/测试点上 JTAG 信号的实际位置。
2. JTAG pinmux 在哪个启动阶段被配置。
3. FT2232H 模块 IO 电压为 3.3V。

具体步骤、风险和 OpenOCD 注意事项见 [debug/vf2-jtag.md](debug/vf2-jtag.md)。

## 调试记录习惯

每个实验文档末尾记录：

- 用到的断点地址/符号
- 关键寄存器和 CSR 值（`a0`、`a1`、`satp`、`sstatus`、`scause`、`stval`）
- 串口关键输出
- 问题原因与修复提交
