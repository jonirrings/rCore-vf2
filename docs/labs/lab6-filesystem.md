# lab6：文件系统与 I/O

对应 rCore-Tutorial 第 6 章，同时完成共享 initrd 机制。

## 目标

- 实现 easy-fs 文件系统。
- 根文件系统镜像通过 DTB `/chosen` 作为 initrd 传给内核。
- 使用内存块设备读取 easy-fs，不依赖 QEMU virtio-blk 启动。

## 需要实现

1. `easy-fs/`、`easy-fs-fuse/` 和内核 `fs/` 模块。
2. `drivers/block/ramdisk.rs`：实现 easy-fs 的 `BlockDevice` trait，按块读取 initrd 物理内存。
3. 从 DTB `/chosen/linux,initrd-start`、`linux,initrd-end` 获取地址和大小：
   - 处理属性宽度和大小端。
   - 将 initrd 区间加入保留区。
   - 如地址不在内核映射范围，建立映射或复制到保留区。
4. `xtask` 生成 `images/initramfs.img`，并把它作为 QEMU `-initrd` 参数。
5. 确认 QEMU + RustSBI 路径确实填写 `/chosen` 的 initrd 属性；不满足时先定位并记录，再调整加载方式但保持同一内核接口。

## 调试验收

- [ ] GDB 检查 `/chosen` 解析出的 initrd start/end。
- [ ] 检查 easy-fs 镜像头和块大小。
- [ ] 能断到 `BlockDevice::read_block` 并跟踪文件读取。

## 验收

- [ ] 第 6 章应用测试通过。
- [ ] 根文件系统完全来自 initrd 内存块设备。
- [ ] QEMU 的 virtio-blk 不再是启动必需项。

## 完成标记

```sh
git commit -am "lab6: easy-fs and initrd-backed root filesystem"
git tag lab6
```
