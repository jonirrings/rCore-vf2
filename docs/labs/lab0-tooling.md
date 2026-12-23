# lab0：工具链、构建与最小内核

状态：基础设施已由仓库准备，基线已提交并打 tag `lab0`；当前按下面步骤验收即可。

## 目标

- 固定 Ubuntu 26.04 上的工具链。
- 用 `cargo xtask` 替代逐命令 Makefile。
- QEMU 10.2 + 新版 RustSBI 能启动最小内核。
- 内核通过标准 SBI 调用输出并关机。
- 能用 GDB/LLDB 在入口停住，且编辑器源码断点可用。

## 已提供

- `rust-toolchain.toml`：Rust 1.100.1，`riscv64gc-unknown-none-elf`，`rust-src`、`llvm-tools-preview`。
- `kernel/`：最小裸机内核，`log` 日志，入口和链接脚本。
- `kernel/src/sbi.rs`：DBCN 写字符和 SRST 关机。
- `firmware/rustsbi-prototyper-jump.bin`：由 RustSBI 当前 main 构建的 0.4.1 jump 固件。
- `xtask`：`doctor`、`build`、`run`、`debug`、`clean`。

## 你需要完成/确认

1. 运行验证：

   ```sh
   cargo xtask doctor
   cargo xtask build
   cargo xtask run
   ```

   期望看到 RustSBI 启动日志和 `[kernel] Hello, world!`，然后正常退出。

2. 阅读 `kernel/src/main.rs`、`sbi.rs`、`entry.asm`、`linker.ld`，理解启动流程和 SBI 调用约定。
3. 确认 `firmware/README.md` 中固件来源和构建方式，记录哈希。
4. 用调试器验证：

   ```sh
   # 终端 1：启动 QEMU，等待调试器连接 :1234
   cargo xtask debug

   # 终端 2：GDB（需要多架构版本）
   sudo apt install gdb-multiarch
   gdb-multiarch -q -x debug/gdb/qemu.gdb

   # 或者终端 2 用 LLDB
   lldb -s debug/lldb/qemu.lldb
   ```

   连接后先停在 RustSBI 复位入口 `0x1000` 附近，设置断点并 `continue` 后在 `_start`（`0x80200000`）/ `rust_main` 停住，单步若干条指令，检查 `satp=0`、栈指针和参数寄存器。

   如果编辑器里源码行断点不生效，先确认 DWARF 源码路径正确：

   ```sh
   llvm-dwarfdump --debug-info images/kernel.elf | grep -m1 DW_AT_comp_dir
   # 应输出仓库的 kernel 目录，而不是 /proc/self/cwd
   ```

   如果显示 `/proc/self/cwd`，先执行 `cargo clean --manifest-path kernel/Cargo.toml` 再 `cargo xtask build`（`kache` 缓存过旧产物时需要清一次）。

## 调试验收

- [ ] 能在 `rust_main` 下断并继续到输出。
- [ ] 能查看 `stext`/`etext` 等符号地址。
- [ ] 理解为什么不再使用课程模板里的旧 `rustsbi-qemu.bin` 和旧 nightly。

## 常见问题

- QEMU 卡住无输出：检查固件路径和 QEMU 版本，`-bios` 必须是 RustSBI Prototyper jump 固件。
- 内核编译失败：确认从 `kernel/` 内或通过 `xtask` 调用 cargo，以便读取 `kernel/.cargo/config.toml`。
- 没有输出但 QEMU 退出：检查是否使用 DBCN 控制台调用，RustSBI Prototyper 不保证支持旧传统控制台。
- GDB 报 `Undefined item: "riscv:rv64"`：用了 Ubuntu 默认 `gdb`，换成 `gdb-multiarch`。
- 连接报 `vMustReplyEmpty`、连上后无法下断或行为异常：先检查是否有旧 QEMU 占用 1234 端口，结束旧进程后重新 `cargo xtask debug`；再用 `gdb-multiarch -ex 'set debug remote 1'` 检查协议交互。源码行断点不生效时优先检查上面的 `DW_AT_comp_dir`。
- QEMU 已退出但 GDB 还报错：QEMU 正常关机会断开连接，在 GDB 里 `quit` 即可。

## 完成标记

基线已经提交并带有 `lab0` 标签，验收时检查 `git log --oneline --decorate` 即可。后续实验从 `lab1` 开始按新提交推进。
