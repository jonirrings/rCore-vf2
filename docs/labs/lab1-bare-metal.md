# lab1：应用程序与基本执行环境

对应 rCore-Tutorial 第 1 章，同时引入 QEMU/VF2 共用启动约定。

## 目标

- 内核入口正确保存启动参数 `a0`（hartid）和 `a1`（DTB 地址）。
- 引入不依赖操作系统的 DTB 解析，读取并打印基础平台信息。
- 封装 SBI 扩展探测，控制台、关机、定时器按能力选择。
- 组织用户程序编译与加载，完成基本用户态程序。

## 需要实现

1. **启动参数**
   - 修改 `entry.asm`：在跳到 Rust 前把 `a0/a1` 传给 `rust_main`，或保存到静态变量。
   - 注意 `clear_bss` 不能覆盖 DTB 所在物理内存。

2. **DTB 解析**
   - 新建 `kernel/src/platform/fdt.rs` 或类似模块。
   - 解析根节点 `compatible`、`#address-cells`/`#size-cells`、`/cpus/timebase-frequency`、`/memory`。
   - 初步打印这些值，用于对比 QEMU 和 VF2 的 DTB。
   - 处理 FDT 头魔数 `0xd00dfeed` 和大端字段读取；DTB 非法时给出明确 panic 信息。

3. **SBI 探测**
   - 实现 `probe_extension(eid)` 检查 DBCN、TIME、SRST 等。
   - 控制台保持 DBCN，失败时尝试传统 console_putchar。
   - 保留 `shutdown` 的停机循环回退。

4. **用户程序**
   - 引入用户程序构建（改造 `user/` 的旧工具链与旧 `#![feature]`）。
   - 先实现 `ch2b_hello_world.rs` 这类最小用户程序；具体按教材第 1 章节奏推进。
   - 用户程序暂时可以嵌入内核镜像，第 6 章再引入 easy-fs/initrd。

## 约束

- 不写死 `CLOCK_FREQ` 和 `MEMORY_END`，即使现在只打印。
- QEMU 专用路径不进入启动关键路径。

## 验收

- [ ] QEMU 启动日志打印 `compatible`、内存范围、timebase=10MHz、启动 hart=0、DTB 地址有效。
- [ ] `cargo xtask build` 仍只产生一份内核。
- [ ] 用户态 Hello 程序能执行并返回。
- [ ] GDB 在入口检查 `a0/a1` 与预期一致。

## 调试

- 在 `_start` 之后、解析 FDT 前断住，检查 `a0/a1` 指向的内存。
- 用 `x/16bx $a1` 确认 DTB 头为 `d0 0d fe ed`。
- 如果 panic，检查 DTB 指针是否在 BSS 清理或栈使用中被破坏。

## 完成标记

```sh
git commit -am "lab1: boot arguments, FDT parsing and basic execution environment"
git tag lab1
```
