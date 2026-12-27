# VF2 DTB

`jh7110-starfive-visionfive-2-v1.3b.dtb` 来自板载 Ubuntu 24.04 的 `/boot/dtb`（Linux 7.0.0-43-generic 提供）。

- 型号：StarFive VisionFive 2 v1.3B
- SHA-256：`0cb49a4a7f500e398d7d3e9d01d51594c035f35f878c798fb3d487da943116d5`
- 用途：`cargo xtask package-vf2` 将它打进 FIT。注意 U-Boot 启动时会自行更新 `/chosen`（包括 boot-hartid 和 initrd 区间）。
