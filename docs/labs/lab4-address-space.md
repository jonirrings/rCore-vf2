# lab4：地址空间

对应 rCore-Tutorial 第 4 章，并完成可移植内存管理骨架。

## 已实现（tag `lab4`）

1. **内存发现与保留区**
   - `platform/fdt.rs` 解析 `/memory`、`/reserved-memory/*/reg`、`/chosen/linux,initrd-start/end` 和 boot hart。
   - `pmm.rs`：管理窗口从 `ekernel` 对齐 4K 起，最多 256MB，结束地址对齐 2MB 以匹配内核大页映射。
   - 位图标记保留帧：内核镜像、DTB 自身、`/reserved-memory`、initrd（存在时）。
   - 启动日志打印 `pmm: managed ...`、内核/DTB 和每个 reserved-memory 区间。
2. **物理页分配器**
   - 静态位图 65536 帧；`alloc_frame` 返回清零的 4K 页；目前不做退出回收（记录为后续可改进项）。
3. **Sv39 页表**
   - `paging.rs`：内核恒等映射 `0x80200000..managed_end`（2MB 大页，S 模式 RWX），内核符号和 GDB 符号保持不变。
   - 每个任务创建独立根页表，映射内核共享区域 + 自己的用户页；`activate` 写 `satp` 并执行 `sfence.vma`。
   - 提供 `walk`、`is_user_mapped`、`is_user_mapped_range`、`is_user_writable` 用于系统调用缓冲区校验。
4. **ELF64 加载**
   - `loader.rs`：解析 ELF64 RISC-V 程序头，按 PT_LOAD 分配物理页、拷贝数据、清零 BSS、设置 U/R/W/X 权限；映射 16 页用户栈。
   - 应用统一链接在用户虚拟地址 `0x10000`，栈顶 `0x10000000`；应用 ELF 嵌入内核。
5. **任务隔离**
   - 调度器给每个任务保存独立页表根；切换任务时切换 `satp`。
   - 用户页错误（如 store/AMO page fault，cause=15）只终止当前任务，继续调度其他任务。
   - 初始任务 `sstatus` 设置 `SUM=1` 以便内核系统调用访问用户缓冲区，访问前用页表验证。

## 调试验收

- [x] GDB 可在缺页异常/陷阱处理处停下，检查 `stval`、`scause`、`satp`。
- [x] 内核恒等映射，GDB 符号地址不变。
- [x] 能区分用户非法地址触发的 page fault，并只终止当前任务。
- 可用 GDB 查看 `satp`、`$stval`、`$scause`；页表根物理地址在启动日志 `task ... root 0x...` 中打印。

## 验收

自动测试：

```sh
cargo xtask test
```

- [x] `pmm: managed ...` 输出 QEMU 管理窗口和保留区；QEMU 不映射全部 256MB 之外的内存，VF2 同样只取 256MB 窗口。
- [x] 11 个 ELF 应用在各自页表下运行并通过原有测试。
- [x] `bad_address` 触发 `store/AMO page fault (code=15), stval=0x0`，SePC 为用户虚拟地址 `0x10006`。
- [x] 3 个异常任务以 `-1` 终止，其余任务正常完成。

## 完成标记

已提交并打 tag `lab4`。
