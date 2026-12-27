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
- [x] lab2：批量应用列表构建、内核上下文保存/恢复、用户陷入与异常终止处理
- [x] lab2：`write`/`exit` 系统调用与多应用顺序运行
- [x] lab3：DTB 驱动的 100Hz 定时器中断与轮转抢占调度
- [x] lab3：协作式 `yield`、`gettimeofday`、每任务独立内存槽与上下文切换
- [x] lab4：DTB 内存/保留区解析、256MB 管理窗口、位图物理页分配器
- [x] lab4：Sv39 内核恒等映射、每任务独立页表与 satp 切换、ELF64 加载
- [x] lab4：用户态页错误隔离与自动化测试
- [x] lab5：进程表、PID、fork 地址空间复制、exec ELF 替换、waitpid 阻塞/唤醒与子进程回收
- [x] lab5：交互式 shell、控制台输入、进程级页表切换与自动化测试
- [x] lab6：easy-fs 库与 easy-fs-fuse 打包工具、只读根文件系统 initrd
- [x] lab6：DTB `/chosen` initrd 解析与保留、内存块设备、文件 fd 与 open/read/close
- [x] lab6：shell `ls`/`cat`，应用 ELF 改由根文件系统加载
- [x] lab7：管道与阻塞读/写唤醒、fd 引用计数、fork 继承与 close 回收
- [x] lab7：用户信号 sigaction/kill/sigprocmask/sigreturn 与测试应用
- [x] lab8：共享地址空间线程、每线程用户栈、gettid/waittid
- [x] lab8：互斥锁、信号量、条件变量（阻塞/唤醒）与测试应用

## 待完成

### QEMU

- [x] QEMU 全章节自动测试

### VF2

- [x] v1.3b DTB 固定进仓库（`dtbs/`）
- [x] FIT 打包脚本（`cargo xtask package-vf2`，同一份 kernel/initramfs）
- [x] U-Boot 手动加载测试（mmc 0:1、0x48000000、bootm）
- [x] 同一 kernel/initramfs 在 VF2 进入 shell 并运行 threads/mutex/semaphore/condvar/pipetest/signal
- [x] UART0 经 FT2232H channel B（/dev/ttyUSB1）收发正常
- [x] FT2232H channel A JTAG TAP/DTM 识别（两个 TAP，第二个为 DTM，5 harts）
- [x] GDB 在 U-Boot `bootm` 前设内核入口硬件断点（`0x80200000`）并验证入口寄存器
- [ ] 串口/PLIC 等可选驱动

## 当前问题

- QEMU `lab0`–`lab8` 全部通过；VF2 已跑通同一 kernel/initramfs 的 U-Boot FIT 启动、多任务/文件系统/管道/信号测试，并已识别 JTAG DTM（5 harts）。JTAG 内核入口断点调试也已完成。
