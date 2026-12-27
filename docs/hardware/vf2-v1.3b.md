# VisionFive 2 v1.3B 实测记录

检查日期：2026-12-23，方式：SSH 登录板载 Ubuntu 后只读查看 `/proc/device-tree` 和系统信息。

## 板卡与软件

| 项目 | 值 |
|---|---|
| 型号 | StarFive VisionFive 2 v1.3B |
| 内存 | 8GB（`MemTotal` 约 7.7GiB） |
| 板载系统 | Ubuntu 24.04.5 LTS，内核 7.0.0-43-generic |
| 固件 | U-Boot `2025.10-0ubuntu0.24.04.2` |
| 启动方式 | SPI flash 中 U-Boot → EFI GRUB → Ubuntu |
| SPI 分区 | `mtd0: spl`、`mtd1: uboot-env`、`mtd2: uboot` |
| SD 卡 | `mmcblk0`，p1 1GB vfat 挂载 `/boot/efi`，p2 ext4 挂载 `/` |
| DTB | `/boot/dtb` 指向 `jh7110-starfive-visionfive-2-v1.3b.dtb` |
| 串口 | `serial0:115200n8`，设备 `/dev/ttyS0` |

## 内存与 CPU

- `/memory@40000000` 的 `reg`：基址 `0x40000000`，大小 `0x2_00000000`（8GB）。
- `/reserved-memory`：
  - `mmode_resv0@40040000`：`0x40040000`，大小 `0x20000`
  - `mmode_resv1@40000000`：`0x40000000`，大小 `0x40000`
- `/chosen/boot-hartid = 4`（旧资料或旧固件中是 1，以当前 DTB 为准）。
- CPU：
  - `cpu@1`–`cpu@4`：`rv64imafdc_zba_zbb`（U74）
  - `cpu@0`：`rv64imac_zba_zbb`（S7 监控核，无 F/D）

## 外设地址

- UART0：`0x10000000`，`reg-shift = 2`，32 位访问（DW APB UART 风格）
- PLIC：`0x0c000000`
- SD 卡控制器：`mmc1` 在 `0x16020000`
- eMMC 控制器：`mmc0` 在 `0x16010000`

## timebase

`/cpus/timebase-frequency` 为 4,000,000 Hz（4MHz）。QEMU 为 10MHz，所以代码必须从 DTB 读取。

## 启动与恢复注意

- 目前不动 SPI flash 和 U-Boot 默认 `bootcmd`。
- 测试 rCore 时在 U-Boot 命令行一次性加载 FIT，失败仍可正常启动 Ubuntu。
- FIT 可放在现有 `/boot/efi`（vfat）分区，需要 sudo 写入。
- 进入 U-Boot 命令行需要 USB-TTL 串口，波特率 115200；不要接 5V，USB-TTL 用 3.3V 并共地。
- 恢复手段：保持现有 U-Boot 和 Ubuntu 分区不动；保留 SD 卡启动方式。

## 与旧笔记的差异

`/home/jr/Projects/WebstormProjects/thoughts/vf2/oreboot_rCore_on_vf2.md` 中部分内容基于旧固件或 oreboot 路线：

- 当前启动 hart 实测为 4，不是 1。
- 当前方案使用 U-Boot + OpenSBI + FIT，不使用 oreboot。
- 内核统一加载到 `0x80200000`，不需要改链接地址到 `0x40200000`。
- 但该文档中的 JH7110 外设地址、JTAG/OpenOCD 注意事项和 UART 细节仍有参考价值。


## 实测启动记录（2026-12）

- 通过 U-Boot 2025.10 手动加载验证：
  - eMMC 为 `mmc 0`，p1 vfat 挂载 `/boot/efi`
  - FIT 放置于 `/boot/efi/rcore-vf2.itb`
  - U-Boot 命令：`load mmc 0:1 0x48000000 rcore-vf2.itb`、`bootm 0x48000000`
  - FIT 中 kernel `load=entry=0x80200000`，DTB 为 v1.3b，ramdisk 为同一份 `initramfs.img`
  - U-Boot 将 ramdisk 放在 `0xfe6cb000..0xfe701e00`、DTB 放在 `0xfe6be000`，写入 `/chosen` initrd 属性
  - 本次 U-Boot 在 hart 2 启动内核，`a0=2`；`/chosen/boot-hartid` 也是 U-Boot 动态写入的 2，内核按传入值运行
  - 内核打印 `memory: 0x40000000..0x240000000 (8192 MiB)`、`timebase-frequency: 4000000 Hz`、`timer: 100 Hz, interval 40000 ticks`
  - 成功挂载 initrd 的 easy-fs 并进入 rCore shell
- 真机 U74 上发现并修复两处指令缓存一致性问题：ELF 首次加载后和 fork 克隆用户页后都需要 `fence.i`，否则会执行旧指令导致 user fault。
- VF2 OpenSBI 不支持 SBI SRST `shutdown`（reset_type=0）关机；内核增加 `reset_type=1/2` cold/warm reboot 回退后，shell `exit` 会触发整板重启并回到 U-Boot/Ubuntu。
- Ubuntu 的 `reboot` 命令本身工作正常；断电/重置后默认仍启动 Ubuntu，不修改默认启动项。
- VF2 实测通过：`cat test.txt`、`hello`、`threads`、`mutex`、`semaphore`、`condvar`、`pipetest`、`signal`；`exit` 触发重启。
