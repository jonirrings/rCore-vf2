# QEMU 固件

## 当前使用的固件

`rustsbi-prototyper-jump.bin`

- 来源：`https://github.com/rustsbi/rustsbi` 当前 main
- 源码 commit：`b539d3a4ea28842f84fd2007d71f8d0b39c45a50`（2026-12-20）
- 工具链：仓库自带 `nightly-2026-08-25`
- 构建命令：

  ```sh
  cd /path/to/rustsbi
  cargo prototyper build jump
  ```

- 产物源路径：`target/riscv64gc-unknown-none-elf/release/rustsbi-prototyper-jump.bin`
- 模式：jump，配置跳转到 `0x80200000`
- SBI 版本：0.4.1

该固件替代了课程模板 ch1 自带的旧 `rustsbi-qemu.bin`（0.3.0-alpha 系列），旧固件在 QEMU 10.2 上无输出，不能使用。

## 说明

- `rustsbi-qemu` 仓库已归档（README 声明项目归档，指向 RustSBI Prototyper）。
- VF2 不使用此文件；VF2 使用板载 OpenSBI + U-Boot。
- 固件构建来源和哈希记录在 `firmware/SHA256SUMS`。
