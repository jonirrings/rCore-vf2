# lab5：进程管理

对应 rCore-Tutorial 第 5 章。

## 目标

- 实现 fork、exec、wait 等进程相关系统调用。
- 支持 shell 和多个用户程序。
- 正确处理启动 hart，不依赖 QEMU 默认 hart 0。

## 需要实现

1. 进程控制块、地址空间复制/替换。
2. 系统调用：fork、exec、waitpid、getpid 等。
3. 空闲/进程退出路径统一走 SBI shutdown/停机循环，不访问 QEMU 专用设备。
4. 保留启动 hart 信息（VF2 为 4），避免假设总是 hart 0。

## 调试验收

- [ ] GDB 能断在 fork/exec/wait 路径。
- [ ] 能查看用户进程页表和切换前后的 `satp`。
- [ ] 进程退出后资源回收正常，不会卡死。

## 验收

- [ ] 第 5 章应用测试通过，能进入 shell。
- [ ] 没有遗留 QEMU 专用关机或硬件假设。

## 完成标记

```sh
git commit -am "lab5: process management and shell"
git tag lab5
```
