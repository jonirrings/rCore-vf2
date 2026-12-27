# 共同启动约定

目标：QEMU 和 VF2 使用同一个 `kernel.bin` 和同一个 `initramfs.img`，只是引导固件和 DTB 不同。

## 产物

| 产物 | 说明 |
|---|---|
| `images/kernel.bin` | 固定链接地址 `0x80200000` 的内核 flat binary |
| `images/kernel.elf` | 同一内核带符号版本，供 GDB 使用 |
| `images/initramfs.img` | easy-fs 根文件系统镜像，作为不透明 initrd 块传入内核 |

VF2 需要的 DTB 不编进内核，由引导环境提供；QEMU 使用 QEMU 生成的 DTB。

## 启动寄存器

两边都遵循 RISC-V S-mode 启动约定：

- `a0` = 启动 hart 的 hartid
- `a1` = 物理内存中的 DTB 地址
- `satp = 0`，从 S 模式开始执行
- 入口地址 `0x80200000`

内核入口必须尽早保存这两个寄存器，清理 BSS 时不能覆盖它们。如果后续使用栈或静态缓冲区，注意 DTB 自身所在内存也要保留。

## 两边加载方式

### QEMU

```sh
qemu-system-riscv64 \
  -machine virt -m 256M -nographic \
  -bios firmware/rustsbi-prototyper-jump.bin \
  -kernel images/kernel.bin \
  -initrd images/initramfs.img
```

内存起点 `0x80000000`，RustSBI 占用 `0x80000000..0x80200000`，内核入口 `0x80200000`。`-initrd` 配合 `-kernel` 会把地址写入 DT `/chosen/linux,initrd-start`、`linux,initrd-end`，lab6 已验证（QEMU 要求 `-initrd` 必须与 `-kernel` 一起使用）。

### VF2

使用板载 U-Boot 2025.10，把同一份内核、initrd 和 v1.3b DTB 打成 FIT：

- `kernel` 的 `load` 和 `entry` 都是 `0x80200000`
- DTB 放进 FIT 的 `fdt` 节点
- initrd 放进 FIT 的 `ramdisk` 节点，由 U-Boot 写入 `/chosen`

U-Boot 的 `bootm` 负责设置 `a0/a1` 并跳转。VF2 的 8GB 内存范围 `0x40000000..0x240000000` 覆盖 `0x80200000`，因此不需要改链接地址。

## 内存规则

- 物理内存范围从 DTB `/memory` 读取。
- 启动时登记并为以下区域保留内存，页分配器不得分配：
  - 内核镜像和 BSS（从 `skernel` 到 `ekernel`）
  - DTB 自身
  - initrd
  - `/reserved-memory` 中所有区域
  - 后续多核的栈、loader 占用区（如明确存在）
- 为控制页表规模，教学内核初期把可管理内存限定在 `ekernel` 之后最多 256MB；QEMU 用 `-m 256M` 对齐。
- initrd 可能位于内核原有映射范围之外，需要按 `/chosen` 提供的物理区间建立映射或先复制到保留区。

## SBI 能力

共用内核只依赖标准 SBI 扩展，并在运行时探测：

| 用途 | 优先 | 回退 |
|---|---|---|
| 控制台输出 | DBCN console_write_byte | 传统 console_putchar |
| 读时间 | TIME 扩展（0x54494D45） | 确认可用的 `rdtime` |
| 定时器 | TIME 扩展 set_timer | 传统 set_timer |
| 关机/复位 | SRST（0x53525354） | 停机循环，串口打印提示 |
| 多核（以后） | HSM（0x48534D） | 单核 |

时间频率从 DTB `/cpus/timebase-frequency` 读取：

- QEMU：10 MHz
- VF2：4 MHz

## 平台识别

不按编译特性选择板子。运行时根据 DT 根节点 `compatible` 和节点存在性决定：

- 关机设备回退（QEMU 的 `sifive,test0` 只作为 QEMU 节点存在时的回退）
- 块设备来源（initrd 内存块优先；QEMU 可选 virtio-blk）
- 串口、PLIC 等后续驱动

## 不同 DTB 的验收

同一份 `kernel.bin` 分别用：

- QEMU 自动生成的 DTB
- VF2 v1.3b DTB

启动后打印实际读到的：

- 根 `compatible`
- DTB 总大小
- 物理内存范围
- timebase 频率
- 启动 hart
- initrd 起止地址
- 被保留的内存区间

这些信息应写入调试日志，方便对比两种环境。
