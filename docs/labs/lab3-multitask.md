# lab3：多道程序与分时多任务

对应 rCore-Tutorial 第 3 章。

## 已实现（tag `lab3`）

1. **任务内存布局**
   - `kernel/src/config.rs`：用户区 `0x80400000..0x80800000`，每任务一个 `0x40000` 槽位，槽底放代码、槽顶为栈，最多 16 个任务。
   - `xtask` 为每个应用生成带独立基址的链接脚本，各任务代码可同时驻留；内核清零槽位后复制镜像。
2. **定时器**
   - `kernel/src/platform/timer.rs`：从 DTB `timebase-frequency` 计算 100Hz 的 tick 间隔（QEMU 10MHz → 100000，VF2 4MHz → 40000）。
   - 通过 SBI TIME 扩展设置下一次触发，使用 `rdtime` 读取当前时间并换算秒/微秒。
3. **任务调度**
   - `kernel/src/scheduler.rs`：轮转调度器，任务控制块保存 `TrapFrame`、状态、名字和内存槽信息。
   - 定时器中断或 `yield` 时保存当前帧并切换到下一个就绪任务；`exit`/fault 标记任务结束并继续调度；全部任务结束后恢复内核上下文。
   - `kernel/src/trap.rs`：`trap_restore_from` 恢复完整寄存器进入任务；任务初始 `sstatus` 设为 SPP=0、SPIE=1，`sie.STIE` 打开定时器中断。
4. **系统调用**
   - 保留 `write(64)`（校验用户区范围）、`exit(93)`。
   - 新增 `yield(124)` 协作让出、`gettimeofday(169)` 返回 DTB timebase 计算的当前时间。
5. **测试应用**
   - 新增 `yield0`、`yield1`、`yield2`（输出 A/B/C 交替）和 `sleep`（`get_time_ms` + `yield` 等待 300ms）。

## 调试

- 定时器中断触发的 `scause` 为 `0x8000000000000005`；可在 `trap_handler` 的 timer 分支或调度函数下断点。
- 检查 `sie.STIE=1`、任务帧 `sstatus.SPIE=1`、`sip.STIP` 和 SBI `set_timer` 返回值。
- `get_time_ms` 返回异常时检查 DTB `timebase-frequency` 和 `rdtime` 是否可用。
- 目前用户区仍是固定物理槽布局，尚无页表；lab4 将改为 Sv39 地址空间。

## 验收

自动测试：

```sh
cargo xtask test
```

- [x] 基于 DTB 频率的 100Hz 定时器工作，QEMU 打印 `timer: 100 Hz, interval 100000 ticks`。
- [x] 多任务轮转：yield 任务交替输出 A/B/C，sleep 任务在等待后输出 OK。
- [x] power3/5/7 在调度并发下均通过，3 个异常任务以 `-1` 终止，汇总 11 个任务。
- [x] 定时器中断可触发（已验证中断处理分支被调用）。

## 完成标记

已提交并打 tag `lab3`。
