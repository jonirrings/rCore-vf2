# lab-vf2：VisionFive 2 上板

前提：QEMU 上 `lab1`–`lab8` 全部完成，`kernel.bin` 和 `initramfs.img` 已稳定。

## 目标

用同一份 `kernel.bin` 和 `initramfs.img`，在 VF2 上通过 U-Boot FIT 启动。

## 准备

1. 固定 v1.3b DTB：
   - 从板载 Ubuntu 的 `/boot/dtb` 复制 `jh7110-starfive-visionfive-2-v1.3b.dtb` 到仓库。
   - 记录来源版本和哈希。
2. 新增 `xtask package-vf2`：
   - 不重新编译内核。
   - 用同一份 `images/kernel.bin`、`images/initramfs.img` 和 DTB 生成 FIT。
   - kernel 的 `load`/`entry` 为 `0x80200000`。
   - 输出校验和，确认和 QEMU 使用的两个文件一致。
3. 确认 USB-TTL 串口可交互，能中断 U-Boot。

## 首次启动

1. 将 FIT 复制到板子现有 `/boot/efi` 分区（不改分区）。
2. 重启板子，串口中断 U-Boot。
3. 手动加载并启动 FIT；不改默认 `bootcmd`：

   ```text
   # 示例，实际 mmc 编号和地址以现场为准
   load mmc 0:1 0x48000000 rcore-vf2.itb
   bootm 0x48000000
   ```

4. 观察内核打印的平台信息，重点核对：
   - `compatible` 为 StarFive VF2
   - 内存基址 `0x40000000`，大小 8GB
   - timebase 4MHz
   - 启动 hart 4
   - initrd 地址在 `/chosen` 中有效
   - 保留区包含 `0x40000000` 附近的固件区和 initrd

## JTAG 调试

FT2232H 到货后按 `docs/debug/vf2-jtag.md` 操作：

- 先确认引脚和 3.3V 电平。
- OpenOCD 扫描 TAP，确认能 halt 启动 hart。
- 在 `bootm` 前设 `0x80200000` 硬件断点，检查入口 `a0/a1`。
- 串口始终作为主日志和恢复手段。

## 已完成（2026-12 实测）

- 已固定 DTB：`dtbs/jh7110-starfive-visionfive-2-v1.3b.dtb`（sha256 `0cb49a4a...`）。
- `cargo xtask package-vf2` 生成 `images/rcore-vf2.itb`，其中 kernel/ramdisk 与 QEMU 使用文件哈希一致。
- 已复制到 VF2 `/boot/efi/rcore-vf2.itb`，通过 UART 中断 U-Boot（默认仍自动启动 Ubuntu）：
  - `load mmc 0:1 0x48000000 rcore-vf2.itb`
  - `bootm 0x48000000`
- VF2 侧确认：8GB RAM、4MHz timebase、100Hz tick=40000、`/chosen` initrd 位于 `0xfe6cb000..0xfe701e00`，easy-fs 挂载成功，进入 shell。
- VF2 实测 `cat test.txt`、`hello`、`threads`、`mutex`、`semaphore`、`condvar`、`pipetest`、`signal` 均通过。
- 真机修复：
  - ELF 加载后和 fork 克隆用户页后增加 `fence.i`（修复 U74 I-cache 导致真机 threads/signal fault）
  - SBI SRST `shutdown` 失败时回退 cold/warm reboot，shell `exit` 在 VF2 上触发整板重启
- JTAG/UART 调试：
  - FT2232H channel B `/dev/ttyUSB1` UART 收发正常
  - channel A + `debug/openocd/vf2.cfg` 识别双 TAP、第二个 TAP 上的 DTM 和 5 个 hart
  - 已验证：GDB 在 U-Boot `bootm` 前设置 `0x80200000` 硬件断点，停在内核入口并读到 `pc=0x80200000, a0=0x2, a1=0xfe6be000, satp=0`；`monitor resume` 后内核正常进入 shell。
- 未改动 U-Boot 默认 `bootcmd`，每次测试通过 U-Boot 命令行一次性启动；Ubuntu 启动仍正常。

## 验收

- [x] 同一份 kernel/initramfs（哈希一致）在 QEMU 和 VF2 启动。
- [x] VF2 能进入用户态和 shell。
- [x] 默认 Ubuntu 启动不受影响，可恢复。
- [x] 记录 U-Boot 命令、DTB、日志和调试结果。
- [x] JTAG 内核入口断点/单步验证。

## 完成标记

VF2 启动与 JTAG 内核入口断点验证均已完成。
