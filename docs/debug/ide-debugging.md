# 命令行、Zed、RustRover 调试 QEMU

核心方式都一样：QEMU 加 `-s -S` 暴露 GDB remote 协议，调试器通过该协议连接；串口仍是 QEMU 的标准输入输出。

先在仓库根目录准备一个暂停等待的 QEMU：

```sh
cargo xtask debug
```

它会构建内核并在 `:1234` 等待，不要关掉这个终端。

## 命令行 GDB

Ubuntu 默认的 `gdb` 不支持 RISC-V，需要装多架构版本：

```sh
sudo apt install gdb-multiarch
gdb-multiarch -q -x debug/gdb/qemu.gdb
```

手动等价：

```sh
gdb-multiarch -q images/kernel.elf \
  -ex 'set architecture riscv:rv64' \
  -ex 'target remote 127.0.0.1:1234'
```

常用：`b rust_main`、`c`、`si`、`info registers`、`p/x $satp`、`x/8i $pc`。

## 命令行 LLDB

系统 LLDB 21 支持 riscv64，QEMU stub 可直接连接：

```sh
lldb -s debug/lldb/qemu.lldb
# 或 rust-lldb -s debug/lldb/qemu.lldb
```

手动等价：

```sh
lldb images/kernel.elf
(lldb) gdb-remote 127.0.0.1:1234
(lldb) register read pc sp satp a0 a1
(lldb) breakpoint set --address 0x80200000
(lldb) continue
```

LLDB 连接后初始会停在 RustSBI 的复位向量 `0x1000` 附近，设置断点后 `continue` 才会到 `0x80200000`。

## Zed

仓库已有 `.zed/debug.json`：

1. 在 Zed 终端里运行 `cargo xtask debug`，保持等待。
2. 按 `F4` 或执行 `debugger: start`。
3. 选择 `QEMU kernel (LLDB remote attach)`。
4. 在源码行号旁设置断点，继续执行。

它使用 CodeLLDB 适配器，配置等价于：

```json
{
  "adapter": "CodeLLDB",
  "request": "attach",
  "targetCreateCommands": ["target create $ZED_WORKTREE_ROOT/images/kernel.elf"],
  "processCreateCommands": ["gdb-remote 127.0.0.1:1234"]
}
```

注意：Zed 的串口输出仍在运行 QEMU 的终端里，调试面板只显示调试器状态。

## RustRover

RustRover 使用 Run/Debug Configuration 里的 Remote Debug 配置（Native Debug 插件）：

1. 先运行 `cargo xtask debug` 让 QEMU 在 `:1234` 等待。
2. 打开 Run/Debug Configurations，新建 `Remote Debug`。
3. 若选择 LLDB：
   - `process connect` URL：`connect://127.0.0.1:1234`
   - Symbol file：仓库下的 `images/kernel.elf`
   - Sysroot 可留空，本机调试不需要 Path mappings
4. 若选择 GDB：
   - `target remote` args：`tcp:127.0.0.1:1234`（或 `127.0.0.1:1234`）
   - Symbol file：`images/kernel.elf`
   - 需在 RustRover 调试器设置中指向支持 RISC-V 的 GDB（如 `gdb-multiarch`）
5. 在 RustRover 的 Debugger 设置中确认使用系统 `/usr/bin/lldb`（或 `/usr/bin/gdb-multiarch`），不要选不支持 RISC-V 的默认 GDB。
6. 启动 Remote Debug，在源码断点或反汇编窗口单步。

## 两种调试器怎么选

| 能力 | GDB（gdb-multiarch） | LLDB 21 |
|---|---|---|
| 连接 QEMU gdbstub | 支持 | 支持（已实测） |
| Rust 源码/符号 | 良好 | 良好 |
| RISC-V CSR、异常、反汇编 | 更完整 | 常用寄存器可用，部分 CSR/后端细节可能不如 GDB |
| Zed | 可用 GDB 适配器 | CodeLLDB，配置已提供 |
| RustRover Remote Debug | 需要 RISC-V GDB | 直接用系统 LLDB |
| VF2 + OpenOCD | 常用、资料多 | 也可用，按 OpenOCD 支持情况 |

建议：**日常命令行和 RustRover/Zed 用 LLDB**，遇到 CSR、异常或复杂断点问题用 `gdb-multiarch` 对照排查。QEMU monitor (`-monitor ...`) 与二者独立，可以一起用。

## 源码断点不生效时先查 DWARF 路径

本机全局 Cargo 配置启用了 `kache`，它会让内核调试信息里的 `DW_AT_comp_dir` 变成 `/proc/self/cwd`。命令行按符号或地址下断点不受影响，但编辑器按源码行下断点时可能无法把 `src/main.rs` 映射回仓库文件。

`xtask` 构建内核时已执行 `env_remove("RUSTC_WRAPPER")` 避开该问题，且 `kernel/.cargo/config.toml` 设置了空 `rustc-wrapper`。重新运行 `cargo xtask build` 后检查：

```sh
llvm-dwarfdump --debug-info images/kernel.elf | grep -m1 DW_AT_comp_dir
```

应输出仓库的 `kernel` 目录，而不是 `/proc/self/cwd`。如果之前已在 Zed 保存过断点，重新构建后关闭再打开断点即可。
