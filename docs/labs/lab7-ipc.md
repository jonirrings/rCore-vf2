# lab7：进程间通信

对应 rCore-Tutorial 第 7 章。

## 已实现（tag `lab7`）

- **管道**：`pipe(59)` 创建环形缓冲区管道，返回两个 fd（3..）；支持阻塞读（空且写者存在）、阻塞写（满且读者存在）、EOF（写者全关返回 0）和 EPIPE（读者全关返回 -1）；close/fork/exec/exit 正确维护引用计数并唤醒等待者。
- **阻塞同步**：阻塞时保存 TrapFrame 并切换进程，不推进 ecall PC；被唤醒后用户态重试系统调用直到完成。
- **信号**：`kill(129)`、`sigaction(134)`、`sigprocmask(135)`、`sigreturn(139)`；信号处理在陷入返回用户前投递，支持最多 4 层嵌套保存帧；默认动作为终止进程，handler=1 为忽略。
- **测试应用**：`pipetest`、`pipe_large`、`signal`，均由 shell 通过 fork+exec 从 easy-fs 加载运行。

## 调试验收

- [x] 可在 `scheduler::block_on_pipe`、`wake_pipe_waiters`、`read_fd_current`、`write_fd_current` 下断查看阻塞与唤醒。
- [x] 可检查 `Process.state=Blocked`、`wait_pipe`、`wait_write` 和管道 `readers/writers/count`。
- [x] 可在 `deliver_signals`、`sigreturn_current` 下断观察信号帧保存恢复。

## 验收

自动测试（`cargo xtask test`）：

- [x] `pipetest` 输出 `Read OK, child process exited!` 和 `pipetest passed!`。
- [x] `pipe_large` 跨进程传输 3000 字节并校验通过。
- [x] `signal` 触发用户处理函数并恢复原控制流，输出 `signal test passed!`。
- [x] 调用方进程异常/退出不影响管道对端唤醒。

## 完成标记

已提交并打 tag `lab7`。
