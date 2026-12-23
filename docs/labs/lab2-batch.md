# lab2：批处理系统

对应 rCore-Tutorial 第 2 章。

## 目标

- 实现特权级切换：内核态与用户态上下文保存恢复。
- 处理用户程序系统调用和异常。
- 按批处理方式加载并运行用户程序。
- 为后续可移植性保留统一的内存/trap 抽象。

## 需要实现

1. 用户上下文与 trampoline。
2. 异常和系统调用入口，`sys_write`、`sys_exit` 等最小系统调用。
3. 用户程序加载地址和内存布局仍可先用固定教学地址，但不能依赖内存绝对结束地址。
4. 更新 `docs/design.md` 描述 trap 流程。

## 调试验收

- [ ] GDB 能在用户 ecall 进入内核 trap 入口处停下。
- [ ] 检查 `scause`、`sepc`、`stval` 和保存的用户寄存器。
- [ ] 用户非法地址访问触发异常并能定位。

## 验收

- [ ] 批处理程序按顺序运行，能输出测试字符串。
- [ ] 内核 panic 路径可控，不依赖 QEMU 专用设备。
- [ ] `cargo xtask run` 正常退出。

## 完成标记

```sh
git commit -am "lab2: batch system and user trap handling"
git tag lab2
```
