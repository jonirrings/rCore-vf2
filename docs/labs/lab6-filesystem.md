# lab6：文件系统与 I/O

对应 rCore-Tutorial 第 6 章，同时完成共享 initrd 机制。

## 已实现（tag `lab6`）

1. **easy-fs 与打包工具**
   - `easy-fs/`：no_std 只读文件系统，512 字节块，超级块魔数 `EAS6`，根目录固定 32 项，文件数据连续存放；实现 `BlockDevice` trait、`EasyFs::new/find/entry/for_each/read_at/read_file`。
   - `easy-fs-fuse/`：宿主工具打包 `images/apps/*.elf` 与 `rootfs/`，生成 `images/initramfs.img`；本次生成 14 个文件、268 块。
2. **initrd 传递与保留**
   - QEMU 必须使用 `-kernel images/kernel.bin -initrd images/initramfs.img`（QEMU 不允许 `-initrd` 单独与 `-device loader` 使用）；实测 `/chosen` 出现 initrd 属性。
   - `platform/fdt.rs` 已解析 `linux,initrd-start/end` 并存入 `FdtInfo`；`pmm::init` 打印并排除 initrd 区间。
   - 若 initrd 位于内核恒等映射 2MB 窗口之外，`paging::map_kernel_identity` 会额外按 4K 映射 initrd 物理页，兼容 VF2 等高端加载地址。
3. **内核块设备与文件系统**
   - `kernel/fs.rs`：`RamDisk` 实现 `BlockDevice::read_block`，从 initrd 物理地址按块读取；启动打印挂载信息和全部文件名。
   - 文件操作：`openat(56)`、`close(57)`、文件 `read(63)`、目录列表 `list(500)`；每个进程有 8 个 fd（0 stdin、1/2 stdout/stderr、3.. 文件），fork 继承、exec 清空。根文件系统当前为只读，`write` 只允许控制台 fd。
4. **从根文件系统加载程序**
   - 内核不再内嵌应用 ELF 表；`loader::load_elf_by_name` 从 easy-fs 读取 ELF 到 64KB 静态缓冲区并加载；初始 shell 与 `exec` 均走文件系统。
5. **shell 与根文件**
   - shell 新增 `ls`、`cat test.txt` 内建命令；`rootfs/test.txt` 内容为 `hello from easy-fs initrd!`。

## 调试验收

- [x] 启动日志打印 `/chosen` 解析出的 `initrd` 物理区间与 `pmm`/`easy-fs` 保留和挂载信息。
- [x] easy-fs 超级块魔数、512 字节块和文件列表可通过启动日志检查。
- [x] 可在 `fs::RamDisk::read_block`、`fs::read_at`、`scheduler::open_current` 下断点跟踪文件读取。

## 验收

自动测试：

```sh
cargo xtask test
```

- [x] 根文件系统完全来自 initrd 内存块设备，QEMU 使用 `-kernel` + `-initrd`，不使用 virtio-blk。
- [x] shell 的 `ls` 列出根目录全部 ELF 程序和文本文件，`cat test.txt` 输出正确内容。
- [x] hello/power/yield/sleep/异常程序均通过 easy-fs 加载并运行。
- [x] 额外用 QEMU `-m 512M` 验证 initrd 落在恒等映射窗口外时仍可读取。

## 完成标记

已提交并打 tag `lab6`。
