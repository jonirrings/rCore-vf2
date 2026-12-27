# lab2：批处理系统

对应 rCore-Tutorial 第 2 章。

## 已实现（tag `lab2`）

1. **用户程序与运行库**
   - `apps/src/lib.rs`：共享 `syscall`/`write`/`exit`/输出宏/panic 处理。
   - `apps/src/bin/`：`hello`、`power3`、`power5`、`power7`、`bad_address`、`bad_instruction`、`bad_register`。
   - 所有 `_start` 加 `#[link_section = ".text.entry"]`，保证 `0x80400000` 为入口。
2. **批处理加载**
   - `kernel/build.rs` 生成内嵌应用表 `APPS`；`xtask` 用 `cargo build --release --bins` 构建并 objcopy 到 `images/apps/`。
   - `kernel/src/batch.rs` 顺序加载应用、清理用户区、进入用户态，等待退出后继续下一个应用并汇总结果。
3. **内核/用户上下文切换**
   - `kernel_enter_user` 保存内核 `ra/sp/s0-s11` 和恢复点，`sret` 进入 U 模式。
   - `kernel_resume_from_user(code)` 从内核陷入栈切回内核栈，恢复 callee-saved 寄存器并携带退出码返回批处理循环。
   - 陷入入口保存全部通用寄存器、`sepc` 和 `sstatus`。
4. **系统调用与异常**
   - `write(64)` 校验用户缓冲区并输出，返回字节数。
   - `exit(93)` 终止当前应用，退出码回传批处理循环，不再直接关机。
   - 用户异常输出 `scause` 名称、`stval`、`sepc`，返回 `-1` 终止当前应用，继续后续应用。
   - 内核态异常打印 panic 信息并走 SBI 关机，不依赖 QEMU 专用设备。
5. **调试**
   - 尚无页表，暂不引入 trampoline；陷入直接由 `stvec` 进入，后续 lab4 再加 trampoline 与页表切换。
   - 可在 `trap_entry`/`trap_handler` 下断，检查 `frame->sepc`、`scause`、`stval` 以及 `frame->regs`（GDB 中 `frame` 结构体布局见 `trap.rs`）。

## 调试验收

- [x] GDB 能在用户 ecall 进入内核 trap 入口处停下。
- [x] 检查 `scause`、`sepc`、`stval` 和保存的用户寄存器。
- [x] 用户非法地址访问触发异常并能定位。

## 验收

自动测试：

```sh
cargo xtask test
```

- [x] 批处理程序按顺序运行，输出 hello/power 测试字符串。
- [x] 三个异常应用被终止并打印退出码 `-1`，批处理继续执行。
- [x] 内核 panic 路径可控，不依赖 QEMU 专用设备。
- [x] `cargo xtask run` 正常关机退出。

## 完成标记

已提交并打 tag `lab2`。
