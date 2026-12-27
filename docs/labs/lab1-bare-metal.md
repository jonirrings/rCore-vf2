# lab1：应用程序与基本执行环境

对应 rCore-Tutorial 第 1 章，同时引入 QEMU/VF2 共用启动约定。

## 目标

- 内核入口正确保存启动参数 `a0`（hartid）和 `a1`（DTB 地址）。
- 引入不依赖操作系统的 DTB 解析，读取并打印基础平台信息。
- 封装 SBI 扩展探测，控制台、关机、定时器按能力选择。
- 组织用户程序编译与加载，完成基本用户态程序。

## 已实现（tag `lab1`）

1. **启动参数**
   - `entry.asm` 保留 `a0/a1` 作为 `rust_main(hart_id, dtb_addr)` 的参数。
   - 启动时打印 `boot hart` 和 `DTB (a1)` 地址。
   - BSS 清理不覆盖 DTB 所在物理内存。

2. **DTB 解析**
   - `kernel/src/platform/fdt.rs`：手写 no_std FDT 解析，带边界检查。
   - 解析并打印根 `compatible`、`#address-cells`/`#size-cells`、`/memory`、`/cpus/timebase-frequency`、`/chosen/boot-hartid`。
   - 处理 FDT 魔数 `0xd00dfeed`、大端字段、字符串块和结构块对齐。

3. **SBI 探测**
   - `kernel/src/sbi.rs`：通过 Base 扩展探测版本和 DBCN/TIME/SRST 可用性并打印。
   - 控制台：DBCN 写字节，缺少 DBCN 时回退传统 console_putchar。
   - 关机：SRST 复位，失败时打印提示并停机循环；定时器：TIME 扩展封装并保留传统回退。

4. **用户程序**
   - 新增 `apps/` 独立用户程序工程，`apps/src/bin/hello.rs` 是无依赖 no_std 程序。
   - `xtask` 先构建 `hello`，生成 `images/hello.bin`，内核通过 `build.rs` 嵌入镜像。
   - 内核把应用复制到 `0x80400000`，设置陷阱向量和陷入栈，`sret` 进入 U 模式。
   - 最小系统调用：`write(64)` 输出到内核控制台，`exit(93)` 打印退出码并关机。
   - lab1 固定用户布局为应用 `0x80400000`、栈顶 `0x80800000`，lab4 引入页表后替换。

## 约束

- 不写死 `CLOCK_FREQ` 和 `MEMORY_END`，即使现在只打印。
- QEMU 专用路径不进入启动关键路径。

## 验收

自动测试：

```sh
cargo xtask test
```

- [x] QEMU 启动日志打印 `compatible`、内存范围、timebase=10MHz、启动 hart=0、DTB 地址有效。
- [x] `cargo xtask build` 仍只产生一份内核。
- [x] 用户态 Hello 程序能执行并返回。
- [x] GDB 在入口检查 `a0/a1` 与预期一致（`a0=0`，`a1` 指向 DTB，首字节 `d0 0d fe ed`）。

## 调试

- 在 `_start` 之后、解析 FDT 前断住，检查 `a0/a1` 指向的内存。
- 用 `x/16bx $a1` 确认 DTB 头为 `d0 0d fe ed`。
- 如果 panic，检查 DTB 指针是否在 BSS 清理或栈使用中被破坏。

## 完成标记

已提交并打 tag `lab1`。后续 lab2 继续在此提交上推进。
