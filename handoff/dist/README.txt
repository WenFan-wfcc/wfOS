wfOS x64 2.2 开发线镜像（2027-01-03 构建）

文件：wfos-x64.iso
大小：2,936,832 B
sha256：920916c83453dd35c25bb009c145f4d6b59e2062b872b3b9b36f3a297418df7d
kernel.bin：628,064 B，sha256 2a24139398f07ffe8cf64b83bec08216b1458efe1b3cd3a0752a170e0d73b7b8
对应源码：GitHub WenFan-wfcc/wfOS main（579cfbb 及之后；见仓库 git log）
启动：BIOS（SeaBIOS）或 UEFI（OVMF，需 owner 签名 image.sig）；QEMU 7.2.22 实测。

本版新增/已实测要点（详见 ../docs/2.2-交付与边界.md）：
  - xHCI 根端口 HID 键鼠 + 环队列 Link TRB 回绕（命令/控制环 70 笔压测通过）；UHCI Hub 回归；
  - WFS 内存盘可写 + 配置盘用户文本文件持久化（note.txt、用户区 8×32KB）；
  - WFO wfo://live 在线拉取 + 真实 Cloudflare TLS 证书链/通配符 SAN 修复；
  - WFA 第 6 暂存槽（5 主槽全满更新先写新槽再擦旧槽）；
  - HDA 实际 PCI IRQ 11 流完成中断；hda-duplex ADC 采集流（ALSA Loopback 注入实测非静音 peak=32715）；HDA 音量/静音持久化（LBA4/5 双副本）；可选 shell 安装状态持久化（LBA6/7）；
  - 可选命令行 wls/wnew/wcat/wrm 界面实测与输入即时重绘；
  - BIOS 路径默认告警；WFOS_REQUIRE_UEFI=1 可拒绝未验签 BIOS 路径。

边界：
  - 微信/QQ/WPS/钉钉/抖音仍不能运行（仅实载记录抖音下载器失败点）。
  - 无 EHCI、xHCI Hub/热插拔/USB3；HDA 无录音/实际中断/通用 codec；BIOS 无镜像验签/TPM/Secure Boot。
  - WFS 用户文件仅 ASCII 文本 ≤32KB/最多8个；配置盘裸扇区无全盘事务/加密签名；可选 shell 仅安装位图持久化。
  - 默认允许未验签 BIOS；真实硬件/VMware 未验证。
