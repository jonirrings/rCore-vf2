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

`debug/openocd/vf2.cfg` 已按实测填写并验证：JTAG 链上有两个相同 IDCODE 的 TAP，RISC-V Debug Module 位于第二个 TAP；OpenOCD 使用 channel A，channel B 保持为 `/dev/ttyUSB1` UART。实测 IDCODE `0x07110cfd`，IR 长度为 5，OpenOCD 识别到 5 个 hart（hart0 XLEN=64）。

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


## 实测结论（FT2232HL + VF2 v1.3B）

- 40-pin 排针 JTAG 引脚：pin35 TMS(GPIO63)，pin36 nTRST(GPIO36)，pin37 TCK(GPIO60)，pin38 TDI(GPIO61)，pin39 GND，pin40 TDO(GPIO44)。
- UART0：pin8 TX(GPIO5)，pin10 RX(GPIO6)，pin6/9/14/39 GND；channel B 对应 `/dev/ttyUSB1`，115200 8N1 可收到 `jr@vf2:~$`。
- 不能只声明一个 TAP：链上有两个 `0x07110cfd`，DMI 数据在第二个 TAP 上；必须创建两个 `jtag newtap` 并把 target 绑定到 `jh7110b.tap`，否则 DTMCS 可读但 DMI 全 0、`target examination failed`。
- OpenOCD 扫描 TAP 时 channel A 会从 `ftdi_sio` 接管（`/dev/ttyUSB0` 消失），channel B 的 UART 不受影响。
- `openocd -f debug/openocd/vf2.cfg` 后可用 GDB 连接 `:3333`。


## 内核入口硬件断点验证（已完成）

1. 在 U-Boot 命令行先 `load mmc 0:1 0x48000000 rcore-vf2.itb`，不要立即 `bootm`。
2. 启动 OpenOCD（配置中 target 带 `-coreid 2`，已验证 8 个硬件 trigger）：
   ```sh
   openocd -f debug/openocd/vf2.cfg
   ```
3. GDB 连接并设硬件断点：
   ```gdb
   set architecture riscv:rv64
   target extended-remote :3333
   hbreak *0x80200000
   continue
   ```
4. 在 UART 执行 `bootm 0x48000000`，GDB 停在内核入口，实测：
   ```text
   pc   = 0x80200000
   a0   = 0x2          # 启动 hart
   a1   = 0xfe6be000   # DTB
   satp = 0x0
   ```
5. `monitor resume` / detach 后内核继续启动并进入 rCore shell。
6. 注意 `-coreid` 必须对应本次 U-Boot 实际启动 hart（本板多次实测为 2；若换成 hart 4 需修改）；OpenOCD 目标默认选错 hart 时 GDB 看到的是别的核/U-Boot 以外的地址。
