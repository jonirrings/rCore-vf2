# rCore on QEMU and VisionFive 2

自学 rCore-Tutorial 的工作区。目标是**同一份内核和根文件系统镜像**，在 QEMU 和 VisionFive 2 上经过不同的引导固件和不同的 DTB 都能启动：

- QEMU：QEMU `virt` + RustSBI（M 模式）+ QEMU 生成的 DTB
- VF2：板载 SPL + OpenSBI + U-Boot（FIT 引导）+ `jh7110-starfive-visionfive-2-v1.3b.dtb`

真机调试先不展开，等 QEMU 上各章实验完成后再上板。真机硬件记录见 [docs/hardware/vf2-v1.3b.md](docs/hardware/vf2-v1.3b.md)。

## 当前状态

- `lab0` 基础设施已就绪：
  - stable Rust 1.100.1 工具链，目标 `riscv64gc-unknown-none-elf`
  - 最小内核可在 QEMU 10.2 + RustSBI Prototyper 0.4.1 上启动并输出 `[kernel] Hello, world!`
  - 内核通过 SBI DBCN 输出、SBI SRST 关机
  - `cargo xtask` 提供基础构建、运行、调试入口
- `lab1` 已完成：
  - 启动参数 `a0/a1` 保存与 DTB 基础解析（内存、timebase、compatible、chosen boot-hartid）
  - SBI Base/TIME/DBCN/SRST 扩展探测
  - `apps/` 最小用户程序构建、嵌入内核并在 U 模式执行、通过系统调用输出和退出
  - `cargo xtask test` 自动检查启动日志和用户程序输出
- `lab2` 已完成：
  - 多用户应用按批处理顺序运行，内核上下文在进入用户态前保存、应用退出后恢复
  - 用户异常不再让内核 panic，而是打印 `scause`/`stval`/`sepc` 并终止当前应用，继续后续应用
  - 覆盖 hello、power3/5/7 和三个异常应用（非法地址、非法指令、读取特权 CSR）
- `lab3` 已完成：
  - 根据 DTB `timebase-frequency` 配置 100Hz 定时器（QEMU 10MHz → 100000 ticks，VF2 4MHz → 40000 ticks）
  - SBI TIME 设置下一次中断，`rdtime` 读取时间，定时器中断驱动轮转抢占
  - 每个任务拥有独立物理槽（代码 + 栈），内核保存/恢复完整陷入帧切换任务
  - 支持 `yield(124)` 协作让出和 `gettimeofday(169)`，新增 yield0/1/2 和 sleep 测试应用
- `lab4` 已完成：
  - 解析 DTB `/memory`、`/reserved-memory`、`/chosen` initrd（如有），从 `ekernel` 起最多管理 256MB 物理内存，并在日志列出保留区
  - 静态位图物理页分配器，分配 4K 帧
  - Sv39 页表：内核恒等映射内核与可管理物理窗口，每个任务独立用户页表并切换 `satp`
  - 应用改为 ELF64，统一链接在用户虚拟地址 `0x10000`，加载器映射 PT_LOAD 段和用户栈；任务间物理页完全隔离
  - 用户非法访问触发页错误（如 `store/AMO page fault`）并只终止当前任务
- `lab5` 已完成：
  - 内核启动 PID 1 的交互式 shell；用户输入通过 SBI DBCN console read 读入
  - 实现进程表、`getpid(172)`、`fork(220)`、`exec(221)`、`waitpid(260)`，以及 `read(63)` 控制台输入
  - `fork` 复制当前进程的 Sv39 用户页表与全部用户页；`exec` 从内嵌 ELF 表按名称加载新镜像并释放旧地址空间
  - `waitpid` 支持阻塞等待、子进程退出唤醒、退出码写回和僵尸进程回收
  - shell 可依次运行 hello、power、yield、sleep 和异常测试程序，异常子进程不影响父 shell
- `lab6` 已完成：
  - 新增只读 `easy-fs` 库与 `easy-fs-fuse` 打包工具，生成 `images/initramfs.img`
  - QEMU 改为 `-kernel kernel.bin -initrd initramfs.img`，内核从 DTB `/chosen` 获取 initrd 区间并保留
  - 新增 `fs.rs` 和内存块设备 `RamDisk`，挂载根文件系统并打印文件列表
  - 新增 `openat(56)`、`close(57)`、文件 `read(63)`、目录列表（自定义 500）；`write` 仅支持控制台 fd
  - shell 支持 `ls`、`cat <file>`；`exec` 改为按名称从根文件系统加载 ELF，不再内嵌应用表
- `lab7` 已完成：
  - 管道对象（512 字节块之外的 4096 字节环形缓冲区）、`pipe(59)`、阻塞读/写与唤醒、fd 引用计数
  - fork 继承管道端点并增加引用，close/exit/exec 正确减少引用并唤醒对端
  - 信号：`kill(129)`、`sigaction(134)`、`sigprocmask(135)`、`sigreturn(139)`，支持用户态信号处理函数和默认终止
  - 新增测试应用 `pipetest`、`pipe_large`、`signal`
- `lab8` 已完成：
  - 线程共享当前进程页表，新线程在 `0x20000000` 起的独立线程栈区分配 8 页用户栈
  - `thread_create(460)`、`waittid(462)`、`gettid(178)`；线程退出后由创建者回收
  - 互斥锁 `mutex_create/lock/unlock`（阻塞等待与唤醒）、信号量 `semaphore_create/up/down`、条件变量 `condvar_create/wait/signal`（释放/重新获取互斥锁）
  - 新增 `threads`、`mutex`、`semaphore`、`condvar` 测试应用；单核基线
- QEMU 阶段 `lab0`–`lab8` 全部完成。
- VF2 阶段（进行中）：
  - `cargo xtask package-vf2` 打包同一份 kernel/initramfs + v1.3b DTB 为 FIT
  - 已通过 U-Boot `load` + `bootm` 在 VF2 进入 rCore shell，实测文件系统、线程、同步、管道、信号
  - 真机修复 U74 I-cache（`fence.i`）与 SBI SRST reboot 回退
  - FT2232H JTAG 已验证：双 TAP、DTM、5 个 hart；在 U-Boot `bootm` 前设 `0x80200000` 硬件断点并读到入口 `pc/a0/a1/satp`（`debug/openocd/vf2.cfg`）

## 环境

本机环境（2026-12）：

- Ubuntu 26.04 x86_64
- rustc / cargo 1.100.1（由 `rust-toolchain.toml` 固定）
- QEMU 10.2.1
- RustSBI Prototyper 0.4.1（从 `rustsbi` 仓库当前 main 构建的 jump 固件）

```sh
# 检查环境
cargo xtask doctor

# 构建内核，产物在 images/kernel.elf 和 images/kernel.bin
cargo xtask build

# 在 QEMU 运行
cargo xtask run

# 自动跑当前（lab8）输出检查（通过 QEMU stdin 向 shell 输入命令）
cargo xtask test

# 启动带 GDB stub 的 QEMU（默认 -s -S，等待 :1234）
cargo xtask debug
```

## 目录结构

```text
.
├── kernel/                 内核工程（独立 Cargo 项目）
├── apps/                   lab 用最小用户程序（lab1 起）
├── user/                   rCore 上游用户程序快照（后续章节参考/改造）
├── easy-fs/                easy-fs 库（后续实现）
├── easy-fs-fuse/           镜像打包工具（后续实现）
├── firmware/               固定版本的 RustSBI QEMU 固件及来源说明
├── xtask/                  宿主侧构建、运行、调试命令
├── images/                 构建产物（git 忽略）
├── debug/                  GDB 脚本与 OpenOCD 配置
├── docs/
│   ├── ROADMAP.md          课程与移植路线
│   ├── PROGRESS.md         当前进度
│   ├── boot-contract.md    QEMU/VF2 共用启动约定
│   ├── portability.md      可移植性约束
│   ├── debugging.md        调试总览
│   ├── hardware/           VF2 实测记录
│   ├── debug/              QEMU GDB 与 VF2 JTAG 操作说明
│   └── labs/               各阶段实验说明
└── tests/                  自动测试脚本与期望输出
```

## 基本约束

1. 发布用的内核只有一个二进制，不允许按 QEMU/VF2 编译不同内核；板级差异在运行时根据 DTB 和 SBI 探测决定。
2. 不写死内存起止地址、时钟频率、启动 hart、块设备类型和关机设备地址。
3. 启动约定：入口在 `0x80200000`，`a0 = hartid`，`a1 = DTB 地址`，根文件系统镜像通过 DTB `/chosen` 传递。
4. QEMU 专用路径必须有运行时条件或明确的回退，不能出现在共用启动路径里。
5. 每完成一个里程碑打一个 git tag（`lab0`、`lab1`……）。

## 调试

- 命令行/Zed/RustRover 调试：见 [docs/debug/ide-debugging.md](docs/debug/ide-debugging.md)
- QEMU GDB：见 [docs/debug/qemu-gdb.md](docs/debug/qemu-gdb.md)
- VF2 串口与 FT2232H JTAG：见 [docs/debug/vf2-jtag.md](docs/debug/vf2-jtag.md)
- 调试总览：见 [docs/debugging.md](docs/debugging.md)
