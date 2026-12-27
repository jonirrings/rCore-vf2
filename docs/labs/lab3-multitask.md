# lab3：多道程序与分时多任务

对应 rCore-Tutorial 第 3 章。

## 目标

- 使用 SBI TIME 扩展设置定时器，时间频率来自 DTB。
- 处理 supervisor timer 中断并驱动任务切换。
- 实现协作式/抢占式调度和应用让出。

## 需要实现

1. `platform/timer.rs`
   - 读取 DTB `timebase-frequency`。
   - 探测 TIME 扩展；使用 `sbi_set_timer` 设置下一次触发。
   - 不写死 12.5MHz 或 10MHz。
2. trap 中处理定时器中断，清中断状态并设置下一次触发。
3. 任务控制块和调度器基础。

## 调试

- QEMU GDB 断定时器中断入口，观察 `scause`、`sie`/`sip` 和下一次触发时间。
- 对比 VF2 频率：QEMU 10MHz 与 VF2 4MHz 下每 10ms 的 tick 数分别是 100000 和 40000。
- 如果定时器不触发：检查 TIME 扩展探测、`sie.STIE`、`sstatus.SIE` 和 `sbi_set_timer` 参数。

## 验收

- [ ] 基于 DTB 频率的 100Hz 定时器工作。
- [ ] 多任务交替执行，测试输出符合预期。
- [ ] GDB 能在定时器中断处停住。

## 完成标记

```sh
git commit -am "lab3: DTB-driven timer and multitasking"
git tag lab3
```
