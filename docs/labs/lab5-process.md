# lab5：进程管理

对应 rCore-Tutorial 第 5 章。

## 已实现（tag `lab5`）

1. **进程控制块与调度**
   - `scheduler.rs` 使用固定进程表，字段包括 `TrapFrame`、状态（Unused/Ready/Running/Blocked/Zombie）、PID、父 PID、名字、页表根、退出码、wait 目标 PID 和退出码指针。
   - PID 1 为初始 `shell` 进程；后续进程通过 fork 分配 PID 和进程槽。
2. **fork**
   - `paging::clone_user_space` 递归复制源页表中的全部用户叶子页到新物理页，并重建内核恒等映射。
   - 子进程帧复制父进程上下文，`a0=0`，`sepc` 指向 ecall 之后；父进程 `a0=子 PID`。
3. **exec**
   - 从用户地址空间读取 NUL 结尾路径，在 `APPS` 内嵌 ELF 表中查找并加载。
   - 使用新页表和重置后的入口/栈帧替换当前进程镜像，切换到新根页表后释放旧地址空间和页表。
4. **waitpid 与退出回收**
   - 支持等待任意子进程（pid=-1）或指定 PID。
   - 子进程退出变为 Zombie；若父进程正在 wait 则唤醒并把退出码写入父进程用户内存；若父进程尚未 wait 则等待其回收。
   - 回收时释放子进程用户页、页表页和根页表，`pmm::free_frame` 归还物理帧。
   - 异常子进程以退出码 -1 结束，不影响父 shell。
5. **控制台输入与 shell**
   - 新增 `read(63)`：从 SBI DBCN `console_read` 读取一个字节写入用户缓冲区，无输入返回 0。
   - `apps/src/bin/shell.rs` 提供提示符、回显、`help`、`exit`；每条命令 fork 子进程 exec 执行，父进程 waitpid 并打印 `[shell] child <pid> exited with code <status>`。
6. **启动 hart 与关机**
   - 启动 hart 继续保存在 `BootInfo` 中，协议不假设 hart 0。
   - 进程/空闲路径统一调用 SBI shutdown 或停机循环，不访问 QEMU 专用设备。

## 调试验收

- [x] GDB 可在 `scheduler::fork_current`、`exec_current`、`wait_current` 下断，查看进程帧与页表根。
- [x] `satp` 随进程切换变化；启动日志打印每个任务的 `root` 和 `exec` 入口。
- [x] 子进程退出后被 waitpid 回收，连续运行多个子进程不会耗尽内存或卡死。

## 验收

自动测试（`xtask` 通过 QEMU stdin 向 shell 发送命令）：

```sh
cargo xtask test
```

- [x] shell 依次运行 hello、power3/5/7、yield0/1/2、sleep，均输出成功并返回退出码 0。
- [x] bad_address、bad_instruction、bad_register 作为子进程失败，退出码 -1，父 shell 继续工作。
- [x] 最终 `scheduler complete: 12 processes, 3 failed`。

## 完成标记

已提交并打 tag `lab5`。
