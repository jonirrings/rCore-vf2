# lab8：并发与同步

对应 rCore-Tutorial 第 8 章。

## 已实现（tag `lab8`）

1. **线程**
   - `thread_create(460, entry, arg)` 在当前进程共享地址空间中创建线程，返回新 TID。
   - 每个线程使用独立虚拟栈区（`0x20000000 + slot * 0x20000`，8 页），映射到共享根页表；初始寄存器 `a0=arg`、`sepc=entry`、`sp=线程栈顶`。
   - `gettid(178)` 返回当前 TID；`getpid` 返回线程组 ID。
   - `waittid(462)` 等待线程退出并返回退出码；线程退出后由创建者回收；共享根页表在最后一个任务退出时才释放。
2. **互斥锁**
   - `mutex_create(463)`/`mutex_lock(464)`/`mutex_unlock(466)`；竞争时阻塞并切换，解锁唤醒等待者；阻塞方在用户态重试系统调用。
3. **信号量**
   - `semaphore_create(467)`/`semaphore_up(468)`/`semaphore_down(470)`；计数为 0 时阻塞，up 唤醒一个等待者。
4. **条件变量**
   - `condvar_create(471)`/`condvar_wait(473)`/`condvar_signal(472)`；wait 原子释放关联互斥锁并阻塞，signal 后重新获得互斥锁才恢复执行；支持 signal 时锁被占用、解锁时转移锁给等待者的路径。
5. **死锁检测**
   - `enable_deadlock_detect(469)` 为兼容桩，返回 0；未实现完整检测。
6. **测试应用**
   - `threads`、`mutex`、`semaphore`、`condvar`；均由 shell 从 easy-fs 加载运行。

## 调试验收

- [x] 可在 `mutex_lock_current`、`wake_mutex_waiters`、`sem_down_current`、`condvar_wait_current` 下断观察阻塞与唤醒。
- [x] 线程切换时 `Process.frame` 保存各自 `sp/sepc/sstatus`，日志打印 TID/TGID。
- [x] 单核 QEMU 下完成竞态递增、信号量阻塞和条件变量时序测试。

## 验收

自动测试（`cargo xtask test`）：

- [x] `threads test passed!`，3 个线程返回各自退出码。
- [x] `mutex test passed! counter=400`。
- [x] `semaphore test passed!`。
- [x] `condvar test passed!`。
- [x] QEMU 全章节（lab0–lab8）自动测试通过，下一步准备 VF2 上板。

## 完成标记

已提交并打 tag `lab8`。
