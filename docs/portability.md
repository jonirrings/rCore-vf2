# 可移植性约束与 QEMU/VF2 差异

原则：内核源码和发布二进制不按板子分叉。板级差异通过 DTB 和运行时探测获得，实在无法探测的硬件能力才做成独立的可选驱动模块。

## 实测对比

| 项目 | QEMU virt | VisionFive 2 v1.3B |
|---|---|---|
| 固件 | RustSBI Prototyper 0.4.1（M 模式） | 板载 SPL + OpenSBI + U-Boot 2025.10 |
| 启动下一级 | RustSBI 直接进入 S 模式 | U-Boot `bootm` 进入 S 模式 |
| 内存基址/容量 | `0x80000000`，由 `-m` 决定 | `0x40000000`，8GB |
| 内核加载地址 | `0x80200000` | `0x80200000`（FIT 指定，同样可用） |
| 固件占用 | `0x80000000..0x80200000` | 低端预留 `0x40000000..0x40060000`，高地址有 U-Boot |
| DTB | QEMU 动态生成 | 固定 `jh7110-starfive-visionfive-2-v1.3b.dtb` |
| 启动 hart | 0（默认单核） | 4 |
| 可用 CPU 核 | RV64GC | hart 1–4 为 U74 `rv64imafdc_zba_zbb`；hart 0 是 S7 监控核 `rv64imac_zba_zbb` |
| timebase | 10 MHz | 4 MHz |
| UART | NS16550A `0x10000000` | `0x10000000`（但初始化与 DT 属性不同） |
| PLIC | `0x0c000000` | `0x0c000000`，中断号映射不同 |
| 块设备 | virtio-mmio（可选） | 无 virtio；根文件系统走 initrd 内存块 |
| 关机 | SBI SRST，另有 `sifive,test0` | SBI SRST（可能不支持断电，回退停机循环） |

## 硬性规则

1. **不写死地址和频率**：内存、时间频率、启动 hart、DTB 地址全部来自启动参数和 DTB。
2. **不访问 M 模式资源**：CLINT 定时器、M 模式 CSR 只能通过 SBI 使用；S 模式不要直接假设能读 `time` CSR。
3. **不依赖固件私有行为**：只使用标准 SBI 扩展，并且调用前探测或保留回退。
4. **启动路径不碰 QEMU 专用设备**：`0x100000` 的 `sifive,test0` 关机只能作为检测到对应 DT 节点时的回退。
5. **保持 Sv39**：教学内容用 Sv39 即可，VF2 的 U74 也不需要依赖 Sv48 等扩展。
6. **编译基线 `riscv64gc`**：不额外启用 Zba/Zbb、向量等扩展；虽然 U74 支持部分扩展，但 hart 0 能力更弱，而且 QEMU 与真机的编译假设应一致。
7. **SMP 延后**：先只运行启动 hart；VF2 上不能把 hart 0 当普通应用核。实现多核时再考虑 SBI HSM。
8. **中断从简到繁**：先只用 SBI 定时器；外部中断以后再根据 DT 解析 PLIC 上下文和中断号。
9. **块设备抽象**：根文件系统统一走 easy-fs + `BlockDevice` trait；QEMU virtio 驱动和 VF2 后续 SD/eMMC 驱动都只是可选实现。

## 从 DTB 读取的信息

- 根 `compatible`
- `/memory` 或带地址的 memory 节点
- `/cpus/timebase-frequency`
- `/chosen/linux,initrd-start`、`linux,initrd-end`
- `/chosen/boot-hartid`（可选，最终以 `a0` 为准）
- `/reserved-memory`
- `/soc/serial*`、`/soc/interrupt-controller*`（后续驱动使用）
- `/aliases`（串口等节点查找）

DTB 中 `#address-cells`/`#size-cells` 和 initrd 属性的单元宽度要按规范处理，不能假设固定 32 位或 64 位。

## 常见陷阱

- VF2 内存不是从 `0x80000000` 开始；内存分配器不能只从 `ekernel` 一路算到固定末尾。
- 8GB 全部按 4K 映射会耗尽时间和页表内存，初期只管理内核后的固定窗口。
- U-Boot 会占用内存高端，不能把整个物理内存交给分配器。
- initrd 可能位于普通内核映射之外，必须保留并建立映射。
- VF2 的 DTB 是 U-Boot 传入的控制 FDT，启动后不要让它被覆盖；需要复制或保留其物理区间。
- 旧文档提到的启动 hart 1 与当前固件实测的 hart 4 不一致，始终以实际 DTB 和 `a0` 为准。
