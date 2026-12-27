# 设计说明

## 当前基线（lab0）

- 内核入口 `kernel/src/entry.asm`：设置启动栈，调用 `rust_main`。
- 链接脚本 `kernel/src/linker.ld`：入口 `0x80200000`，导出各段边界符号。
- 控制台 `kernel/src/console.rs`：通过 `sbi::console_putchar` 输出。
- SBI `kernel/src/sbi.rs`：
  - 使用标准 SBI v0.2+ 调用约定
  - DBCN 扩展写单字节
  - SRST 扩展关机
- 日志 `kernel/src/logging.rs`：`log` crate 的简单实现。
- 构建 `xtask/src/main.rs`：构建内核 ELF 并转成 flat binary，调用 QEMU。
- 固件 `firmware/rustsbi-prototyper-jump.bin`：RustSBI 0.4.1，jump 模式，跳转地址 `0x80200000`。

## lab1 新增内容

- `entry.asm` 保持 `a0/a1` 传给 `rust_main(hart_id, dtb_addr)`。
- `platform/fdt.rs`：手写最小 FDT 解析器，读取根 `compatible`、`#address-cells`/`#size-cells`、`/memory`、`/cpus/timebase-frequency`、`/chosen/boot-hartid`。
- `sbi.rs`：Base 探测、DBCN 控制台及传统 console 回退、TIME/SRST 探测与封装。
- `trap.rs`：`stvec` 陷入入口、`sscratch` 切换内核陷入栈、最小 `write`/`exit` 系统调用、U 模式进入。
- `apps/`：独立用户程序工程；`apps/src/bin/hello.rs` 以固定地址 `0x80400000` 链接，由 `kernel/build.rs` 嵌入内核镜像。
- `xtask`：先构建用户程序再构建内核，`cargo xtask test` 校验 lab1 串口输出。

注意：lab1 的用户程序地址和栈顶仍是教学用固定布局（`0x80400000`/`0x80800000`），后续有地址空间后再改为页表映射；DTB 内存解析已经为后续动态内存管理打基础。

## lab2 新增内容

- `apps/src/lib.rs`：用户程序共享最小运行库，提供 `syscall`、`write`、`exit`、格式化输出宏和 panic 处理。
- `apps/src/bin/`：批处理测试应用：`hello`、`power3`、`power5`、`power7`、`bad_address`、`bad_instruction`、`bad_register`。
- 所有应用的 `_start` 放在 `.text.entry`，保证加载地址 `0x80400000` 是入口。
- `kernel/build.rs`：按固定顺序复制并生成 `APPS: &[(&str, &[u8])]` 内嵌表。
- `kernel/src/batch.rs`：顺序加载应用、清理临时用户区、调用 `trap::run_user`，打印每个应用的退出码，最后汇总并关机。
- `kernel/src/trap.rs`：
  - `kernel_enter_user` 保存内核 `ra/sp/s0-s11` 到 `KERNEL_CTX`，设置 `sepc`/`sscratch`/`sstatus` 后 `sret` 进入 U 模式。
  - `kernel_resume_from_user(code)` 恢复内核栈和 callee-saved 寄存器，把退出码作为返回值交回批处理循环，并恢复 `sscratch` 指向陷入栈顶。
  - 用户陷入入口保存完整 32 个通用寄存器及 `sepc`/`sstatus`；用户系统调用 `write(64)`、`exit(93)`。
  - 用户异常（非法地址、非法指令等）输出原因、`stval`、`sepc`，终止当前应用并继续批处理；S 模式异常打印内核 panic 并关机。
- 目前尚无页表，因此 trap 直接使用 `stvec`，`scause=8`（U 模式 ecall）和 `sstatus.SPP` 区分用户/内核陷入；trampoline 与页表在 lab4 引入。

已知边界：应用加载区和栈仍是固定教学地址；`write` 只允许访问用户区 `[0x80400000, 0x80800000)`。

## lab3 新增内容

- `config.rs`：用户区 `0x80400000..0x80800000`，每个任务占 `0x40000` 槽（底部代码、顶部栈），最多 16 个任务。
- `xtask`：为每个应用生成独立链接脚本，基址按槽位递增；应用槽互不重叠，可同时驻留内存。
- `platform/timer.rs`：由 DTB `timebase-frequency` 计算 100Hz 的 tick 间隔，SBI TIME 编程下一次中断，`rdtime` 读取当前时间并换算 gettimeofday。
- `scheduler.rs`：轮转任务调度器，保存/恢复 `TrapFrame`；支持定时器抢占、`yield` 协作切换、`exit` 正常退出和 fault 终止。
- `trap.rs`：
  - 新增 `trap_restore_from` 从任务帧恢复全部寄存器并 `sret` 进入用户任务。
  - 定时器中断（scause 中断位 + code 5）：重新设定时器并切换到下一个就绪任务。
  - 系统调用新增 `yield(124)`、`gettimeofday(169)`；`write(64)` 校验整个用户区范围。
  - 任务初始 `sstatus` 保留 UXL 等字段并设置 SPIE=1；启动前打开 `sie.STIE`。
- `apps/`：新增 `yield0/yield1/yield2` 和 `sleep`，`apps/src/lib.rs` 提供 `yield_`、`get_time_ms`。
- 定时器频率完全来自 DTB；当前使用 `rdtime` 读取 SBI time CSR，后续若真机固件不开放该 CSR 需在平台层增加回退方案（记录在 portability 约束中）。

## lab4 新增内容

- `platform/fdt.rs`：新增解析 `/reserved-memory/*/reg` 与 `/chosen/linux,initrd-start/end`。
- `pmm.rs`：静态 65536-bit 位图物理页分配器；管理窗口从 `ekernel` 对齐处起最多 256MB 且对齐到 2MB；按 DTB 内存、内核镜像、DTB、`/reserved-memory`、initrd 标记保留帧；`alloc_frame` 返回清零的 4K 物理页。
- `paging.rs`：Sv39 实现。
  - 内核恒等映射 `0x80200000..managed_end`，使用 2MB 大页、S 模式 RWX。
  - 每个用户任务独立根页表；用户页 4K 映射并带 U 位；`activate(root)` 写 `satp`（Sv39, ASID=0）并 `sfence.vma`。
  - 提供页表遍历、用户页可读/可写检查供系统调用校验缓冲区。
  - 所有任务页表共享内核恒等映射，因此陷入处理和 GDB 内核符号保持稳定。
- `loader.rs`：最小 ELF64 RISC-V 解析器；按 PT_LOAD 分配并映射物理页、复制文件内容、清零 BSS、设置 R/W/X/U 权限；映射固定 16 页用户栈。
- 用户地址空间统一为代码基址 `0x10000`、栈顶 `0x10000000`（16 页）；应用 ELF 由 `xtask` 构建后嵌入内核。
- 任务初始 `sstatus` 增加 `SUM=1`，允许内核在系统调用中访问用户页（访问前仍用页表验证）。切换任务时通过 `paging::activate` 切换 `satp`。
- lab4 阶段尚无空闲页回收，也不支持按需分页/mmap/sbrk；lab5 已补齐用户地址空间回收，按需分页/mmap/sbrk 留待后续扩展。

## lab5 新增内容

- **进程表**：`scheduler.rs` 用固定进程表管理 `Unused/Ready/Running/Blocked/Zombie` 状态、PID、父进程、名字、页表根、退出码和 wait 参数；最多 16 个进程。
- **初始进程**：内核加载内嵌 `shell` ELF 为 PID 1，其他应用通过 `exec` 按名称从 `APPS` 表查找加载。
- **系统调用**：新增 `read(63)`（fd 0 从 SBI DBCN console read 读取一个字符，无数据返回 0）、`getpid(172)`、`fork(220)`、`exec(221)`、`waitpid(260)`。
- **fork**：`paging::clone_user_space` 遍历源页表的用户叶子页，逐页分配新物理页并复制内容、保留 R/W/X/U 权限，生成新根页表；内核共享恒等映射重新建立。子进程返回 0，父进程返回子 PID。
- **exec**：从用户内存读取 NUL 结尾路径，查找内嵌 ELF，加载到新页表，重置入口和用户栈；激活新 `satp` 后释放旧用户地址空间和页表。
- **waitpid**：若存在已退出子进程则直接回收并写回退出码；否则阻塞父进程，子进程退出时唤醒父进程、通过当前父页表写入退出码并设置返回值。被直接唤醒的子进程在切回父页表后立即回收，避免重复僵尸。
- **资源回收**：`pmm::free_frame` 和 `paging::free_user_space` 回收用户页、页表页和根页表；父子切换时先切 `satp` 再释放旧页表。
- **shell**：`apps/src/bin/shell.rs` 提供提示符、行编辑回显、`help`、`exit`；每条命令通过 fork + exec 子进程执行，父进程 waitpid 并打印子进程退出码。

## lab6 新增内容

- `easy-fs/`：no_std 只读文件系统库。512 字节块；块 0 超级块，块 1..=4 根目录固定区（32 项、每项 64 字节），块 5 起连续数据块；提供 `EasyFs<D: BlockDevice>` 的挂载、查找、遍历和 `read_at`/`read_file`。
- `easy-fs-fuse/`：宿主打包工具，把 `images/apps/*.elf`（去掉 `.elf` 作为文件名）和 `rootfs/` 文件打包成 `images/initramfs.img`。
- `kernel/fs.rs`：实现 `RamDisk` 内存块设备，按物理地址读取 initrd；全局挂载 `EasyFs`，启动时打印文件列表；提供 `find`、`read_at`、`read_file`、`list_names`。
- 启动约定：QEMU 使用 `-kernel images/kernel.bin -initrd images/initramfs.img`；内核从 DTB `/chosen` 解析 initrd 起止，`pmm` 将其排除分配；若 initrd 落在内核恒等映射大页窗口外，`paging` 在每次创建页表时额外建立 supervisor 恒等映射，保证 VF2 等加载地址可用。
- 进程 fd 表：每个进程最多 8 个 fd，0 为标准输入、1/2 为控制台输出，3.. 为 easy-fs 打开文件；fork 继承 fd 表，exec 清空。
- 系统调用：`openat(56)`（自定义简化 ABI：a0=路径、a1=flags）、`close(57)`、文件 `read(63)`、目录列表 `list(500)`；`write(64)` 只允许控制台 fd，根文件系统只读。
- `loader`：应用不再内嵌内核，`load_elf_by_name` 从 easy-fs 读取到 64KB 静态缓冲区后按 ELF 加载；初始 shell 和 `exec` 都从根文件系统加载。
- `shell`：新增 `ls` 和 `cat <file>` 内建命令；测试根文件为 `rootfs/test.txt`。

## lab7 新增内容

- **管道**：`scheduler.rs` 内固定 8 个管道对象，每个 4096 字节环形缓冲区，维护读写位置、字节数和读者/写者引用计数。进程 fd 表扩展为 `FdKind`（Empty/File/PipeRead/PipeWrite），最多 16 个 fd。
- **阻塞与唤醒**：管道空且还有写者时 `read` 保存当前 TrapFrame、标记 `Blocked` 并切走，不推进 `sepc`，恢复后由用户重新执行 ecall；写入数据后唤醒读等待者，读出数据后唤醒写等待者；写者/读者全部关闭时返回 EOF/错误并唤醒对端。`wait_pipe`/`wait_write` 字段记录阻塞原因。
- **fd 生命周期**：fork 复制 fd 并增加管道端点引用；close 减少引用，双端为 0 时释放管道；exec 清空并关闭旧 fd；进程退出时关闭全部 fd。
- **信号**：进程保存 32 个信号处理函数、信号屏蔽字、pending 位图以及最多 4 层信号处理保存的 TrapFrame。`kill` 设置目标 pending 并唤醒阻塞目标；在系统调用/定时器陷入返回前 `deliver_signals` 取最小 pending 信号：处理函数为 0 默认终止，为 1 忽略，否则保存当前帧、设置 `sepc=handler`、`a0=信号号`；`sigreturn` 恢复保存帧和屏蔽字。`sigaction` 读写用户 `SignalAction`（handler 与 mask，16 字节布局），`sigprocmask` 设置屏蔽字。
- **测试应用**：`pipetest`（双向管道字符串传递与 fork/wait）、`pipe_large`（3000 字节跨进程管道传输）、`signal`（用户处理函数 + sigreturn）。

## lab8 新增内容

- **线程**：`scheduler.rs` 新增 `thread_create_current/waittid_current/current_tid`。线程与创建进程共享根页表和地址空间，`Process.is_thread=true`，`parent` 记录创建者 TID，`tgid` 为进程组（主进程 PID）。每个线程槽在虚拟地址 `0x20000000` 起按槽位分配 8 页（32KB）用户栈并映射到共享页表；`thread_create` 复制父线程 TrapFrame 状态，`sepc=entry`、`a0=arg`、`sp=线程栈顶`。
- **回收**：线程退出变为 Zombie；`waittid` 回收后返回退出码；`waitpid` 跳过线程，`waittid` 只匹配线程；新增 `release_root_if_unused`，只有共享该根页表的全部任务都退出后才释放用户地址空间。主进程 `getpid` 返回 tgid，`gettid` 返回当前 TID。
- **同步原语**：固定 16 个槽位的全局同步表：
  - 互斥锁：`mutex_create(463)`/`mutex_lock(464)`/`mutex_unlock(466)`。锁被占用时保存 TrapFrame、`Blocked` 并切换；不推进 ecall PC，唤醒后在用户态重试；解锁唤醒下一个等待者。`blocking` 参数暂统一按阻塞实现。
  - 信号量：`semaphore_create(467)`/`up(468)`/`down(470)`。计数为 0 时 `down` 阻塞并重试；`up` 增加计数并唤醒一个等待者。
  - 条件变量：`condvar_create(471)`/`wait(473)`/`signal(472)`。`wait` 释放关联互斥锁并把当前帧推进到系统调用之后再阻塞；`signal` 若互斥锁空闲则直接转移锁并唤醒，否则标记为 `wait_sync=4` 等待互斥锁；`mutex_unlock` 将锁直接转移给这类 waiter（其 ecall 已返回）。
  - `enable_deadlock_detect(469)` 目前为兼容桩，返回 0，未实现死锁检测算法。
- **测试应用**：`threads`（3 线程创建/退出码回收）、`mutex`（4 线程 ×100 次递增校验 400）、`semaphore`（2 线程阻塞等待双 up 唤醒）、`condvar`（等待标志、signal 后重新获取互斥锁）。
- 同步对象为全局表项，进程退出时暂不回收同步 ID；单核实现，无 SMP/自旋锁并发。

## 后续目标结构

随着实验推进逐步拆分，不预先创建空模块：

```text
kernel/src/
├── main.rs
├── entry.asm
├── linker.ld
├── arch/riscv64/    启动参数保存、trap、CSR、页表、上下文恢复
├── platform/        FDT 解析、SBI 探测、控制台、定时器、关机、运行时平台选择
├── drivers/         ramdisk、virtio-blk、后续 UART/PLIC/MMC
├── mm/              地址空间、页分配器、保留区
├── task/            任务/进程管理与调度
├── fs/              easy-fs 与文件描述符
├── syscall/         系统调用分发与实现
└── sync/            自旋锁、睡眠锁等
```

## 关键设计决策

- **单二进制**：不引入按板子切换的编译 feature 或 `#[path]` 板级文件；在 `platform` 里根据 DTB/SBI 能力做运行时选择。
- **启动信息结构**：入口保存 `a0/a1`，解析 DTB 后形成统一的启动信息，包括内存区、保留区、initrd 区间、时间频率、启动 hart。
- **initrd 即根文件系统**：easy-fs 镜像作为不透明块设备输入，不实现 Linux cpio 格式。
- **内存窗口限制**：初期只管理内核后一段固定上限的内存，降低页表复杂度和避开 U-Boot 高端占用。
- **调试优先**：保留符号和帧指针；关键入口和异常路径便于 GDB 断点。
