# lab4：地址空间

对应 rCore-Tutorial 第 4 章，并完成可移植内存管理骨架。

## 目标

- 实现 Sv39 页表和内核/用户地址空间隔离。
- 物理内存范围和保留区来自 DTB。
- 打开页表后仍保持内核符号和 GDB 调试可用（恒等映射）。

## 需要实现

1. **内存发现**
   - 从 DTB `/memory` 得到内存区。
   - 建立启动内存信息结构：内存区、保留区、DTB 区、initrd 区、内核镜像区。
   - 初期管理窗口：从 `ekernel` 起最多 256MB，避开高端区域。
2. **保留区**
   - 页分配器绝不能分配 DTB、`/reserved-memory`、initrd。
   - 打日志列出保留区间，方便真实板卡上核对。
3. **Sv39**
   - 恒等映射内核镜像和必要的 MMIO（初期只映射实际用的）。
   - 用户页表和 `satp` 切换。
   - ELF 加载。

## 调试验收

- [ ] GDB 停在缺页异常，检查 `stval`、`scause`、`satp`。
- [ ] 检查内核页表项，确认内核恒等映射。
- [ ] 能定位用户地址映射错误。

## 验收

- [ ] 第 4 章应用测试通过。
- [ ] 不写死 `MEMORY_END`，不映射全部 8GB。
- [ ] 日志能打印 QEMU/VF2 各自的内存与保留区。

## 完成标记

```sh
git commit -am "lab4: Sv39 address space and DTB-derived memory map"
git tag lab4
```
