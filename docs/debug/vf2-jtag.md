# VF2 串口与 FT2232H JTAG 调试

VF2 阶段排在 QEMU 全部实验之后。FT2232H 到货前只准备接线和配置，不上板试探。

## 安全与接线

- FT2232H 模块的 VCCIO 必须是 **3.3V**，与 VF2 共地；不要接 5V。
- 断电接线，检查后再上电。
- 先确认 VF2 v1.3B 原理图中 JTAG 引脚是否引出到 40-pin 排针或测试点。参考：
  - 本地 `/home/jr/Documents/embeded/starfive/` 中的 VisionFive2 文档和原理图
  - StarFive U-Boot SPL 中的 JTAG pinmux 配置
- 常见 FT2232H MPSSE 映射（以模块丝印为准）：
  - AD0 = TCK
  - AD1 = TDI
  - AD2 = TDO
  - AD3 = TMS
  - AD4 = TRST（可选）
  - AD5 = SRST（可选）
- 先只接 TCK/TMS/TDI/TDO/GND；确认能扫描到 TAP 后再考虑复位脚。
- 线尽量短，初始时钟降到 100–500 kHz。

## 先串口，后 JTAG

1. USB-TTL：3.3V，接 UART0，115200 8N1，共地，TX/RX 交叉。
2. 上电确认 U-Boot 输出，能中断到命令行。
3. 用现有 `/boot/efi` 中的 FIT 做一次正常启动，确认串口能看到内核日志。
4. 再接入 OpenOCD，做 halt、读寄存器和内存。

串口正常是回退保障；JTAG 失败不阻塞上板。

## OpenOCD 探测顺序

1. 确认 OpenOCD 支持当前 FT2232H 和 RISC-V `riscv-013` 目标。
2. 按实际引脚写适配器配置，从低速开始，扫描 TAP 得到 IR 长度和 IDCODE，不照抄未知参数。
3. 初始 `-work-area-phys` 使用 L2 LIM/SRAM 区域（从 `0x08000000` 起，避开 bt0/SPL），**不要用 DDR 地址**，此时 DDR 可能尚未初始化。
4. 等 U-Boot 初始化 DDR 后再读写 DRAM。
5. 正常情况下不通过 OpenOCD 随意拉板级复位；优先“上电/重启后 attach”。

`debug/openocd/vf2.cfg` 目前是占位模板，确认引脚和扫描结果后再填实际参数。

## 调试内核

1. 启动到 U-Boot 命令行（DDR 已初始化）。
2. OpenOCD 启动并 attach，GDB 使用 `debug/gdb/vf2.gdb`。
3. 在 U-Boot 执行 `bootm` 之前，在 GDB 设置硬件断点：

   ```gdb
   hbreak *0x80200000
   continue
   ```

4. 回到串口执行 FIT 启动命令。
5. 内核停在入口后检查：
   - `a0` 是否为 4（启动 hart）
   - `a1` 是否为 DTB 地址
   - `satp` 是否为 0
   - `mstatus`/`sstatus` 等状态
6. 单步进入早期 Rust 代码。

限制与注意事项：

- RISC-V Debug Module 的硬件 trigger 数量有限，优先用硬件断点。
- JTAG 访问的是物理地址，不是内核当前 `satp` 的虚拟地址。内核使用恒等映射时内核符号可以直接用；用户虚拟地址需要查页表，用户态问题优先在 QEMU 复现。
- 多核以后要明确操作哪个 hart；QEMU 阶段先保持单核习惯。
- 如果 JTAG pinmux 只在更晚阶段配置，就接受无法调试最早 BootROM/SPL 阶段，专注从 U-Boot 到内核的交接。

## 预期验收

- [ ] 串口看到 U-Boot 和手动加载 FIT 的完整日志
- [ ] OpenOCD 能 halt/continue 启动 hart，读写内存
- [ ] GDB 能停在内核入口并检查 `a0/a1`
- [ ] 能在内核关键函数设置硬件断点
- [ ] 调试失败时可通过串口和现有 Ubuntu 启动恢复
