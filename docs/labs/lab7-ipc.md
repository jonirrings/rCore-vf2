# lab7：进程间通信

对应 rCore-Tutorial 第 7 章。

## 目标

- 实现管道、信号等进程间通信机制。
- 继续保持无板级假设，不引入 QEMU 专用硬件访问。

## 需要实现

- 按教材实现 pipe/signal 相关系统调用和同步。
- 新涉及的内存和文件描述符仍遵循统一内存/文件抽象。

## 调试验收

- [ ] GDB 能断在 pipe 读写阻塞/唤醒路径或信号处理路径。
- [ ] 出现死锁或未唤醒时，检查任务状态和等待队列。

## 验收

- [ ] 第 7 章应用测试通过。
- [ ] QEMU 产物仍只有同一份内核和 initrd。

## 完成标记

```sh
git commit -am "lab7: inter-process communication"
git tag lab7
```
