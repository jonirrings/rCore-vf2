# 路线图

单棵代码树、不切章节分支。每完成一个阶段提交一次并打 tag。

## 总原则

- 先完成 QEMU 上的全部实验，再做 VF2。
- 可移植性要求从一开始分摊到每一章，避免最后重构。
- 内核和根文件系统最终只有一份产物：`images/kernel.bin` 和 `images/initramfs.img`。
- 每个阶段都要保持可调试：QEMU 上能用 GDB 停在关键位置。

## 阶段

| 阶段 | 内容 | 关键交付 | 状态 |
|---|---|---|---|
| lab0 | 基础设施与裸机 Hello | 工具链、xtask、SBI 控制台/关机、QEMU 运行 | 已完成（基线） |
| lab1 | 应用程序与基本执行环境 | 启动参数保存、DTB 解析入口、SBI 扩展探测、用户程序加载 | 待开始 |
| lab2 | 批处理系统 | 用户态、trap、系统调用、应用切换 | 待开始 |
| lab3 | 多道程序与分时多任务 | SBI TIME、定时器中断、任务切换、调度 | 待开始 |
| lab4 | 地址空间 | Sv39 页表、ELF 加载、内存范围来自 DTB、保留区管理 | 待开始 |
| lab5 | 进程管理 | fork/exec/wait、shell、启动 hart 正确处理 | 待开始 |
| lab6 | 文件系统与 I/O | easy-fs、initrd 内存块设备、`/chosen` 取 initrd | 待开始 |
| lab7 | 进程间通信 | pipe/signal 等 | 待开始 |
| lab8 | 并发与同步 | 线程、互斥锁、信号量、条件变量 | 待开始 |
| lab-vf2 | VF2 上板 | FIT 打包、U-Boot 加载、串口/JTAG 验证 | 等待 QEMU 全部完成 |

## 每阶段固定要求

1. 更新 `docs/PROGRESS.md`。
2. 在 `docs/labs/labN-*.md` 记录实际决策和遇到的问题。
3. `cargo xtask build` 成功，`cargo xtask run` 输出符合预期。
4. 通过 GDB 验证该阶段关键路径（见各实验文档的“调试验收”）。
5. 提交并打 tag：`git tag labN`。

## 上板顺序（lab-vf2）

先不修改开发板任何启动配置，按以下顺序：

1. USB-TTL 串口确认 U-Boot 命令行可交互。
2. 把 FIT 放到现有 `/boot/efi` 分区，U-Boot 命令行手动 `load` + `bootm`。
3. FT2232H 到货后按 `docs/debug/vf2-jtag.md` 探测 TAP、halt、断点。
4. 确认 kernel/initrd 与 QEMU 产物哈希一致。
5. 后续再考虑 UART/PLIC 驱动、SMP、SD 卡驱动。
