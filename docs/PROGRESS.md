# 进度

## 已完成

- [x] 仓库结构、规划文档和调试文档
- [x] RustSBI 上游检查与 QEMU 固件更新
- [x] stable Rust 1.100.1 基线工具链
- [x] `xtask` 的 doctor/build/run/debug/clean
- [x] QEMU 10.2 + RustSBI Prototyper 0.4.1 启动最小内核
- [x] SBI DBCN 输出与 SBI SRST 关机
- [x] lab1：启动参数保存、DTB 基础解析、SBI 扩展探测
- [x] lab1：最小用户程序编译、嵌入、U 模式执行与退出
- [x] lab1：`cargo xtask test` 自动检查 QEMU 输出

## 待完成

### QEMU

- [ ] lab2：批处理与系统调用
- [ ] lab3：定时器与调度（频率来自 DTB）
- [ ] lab4：Sv39 与内存保留区
- [ ] lab5：进程与 shell
- [ ] lab6：easy-fs + initrd 内存块设备
- [ ] lab7：进程间通信
- [ ] lab8：并发与同步
- [ ] QEMU 全章节自动测试

### VF2

- [ ] v1.3b DTB 固定进仓库
- [ ] FIT 打包脚本（同一份 kernel/initramfs）
- [ ] U-Boot 手动加载测试
- [ ] FT2232H + OpenOCD 调试
- [ ] 串口/PLIC 等可选驱动

## 当前问题

- 无。`lab1` 已通过 QEMU 自动测试。
