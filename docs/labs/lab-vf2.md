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

## 验收

- [ ] 同一份 kernel/initramfs（哈希一致）在 QEMU 和 VF2 启动。
- [ ] VF2 能进入用户态和 shell。
- [ ] 默认 Ubuntu 启动不受影响，可恢复。
- [ ] 记录 U-Boot 命令、DTB、日志和调试结果。

## 完成标记

```sh
git commit -am "vf2: boot same kernel and initramfs through U-Boot FIT"
git tag lab-vf2
```
