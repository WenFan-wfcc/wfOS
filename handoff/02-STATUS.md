# 当前状态（2027-01-02，2.2 开发线）

**权威结论：目标未全部完成。** 逐项“已实测 / 未做”以 `docs/2.2-交付与边界.md` 为准；本文件给出权威数字与已完成清单。

## 权威数字

- main：`1cd54c4`（GitHub `WenFan-wfcc/wfOS`，已推送；本包为源码快照）。
- 最终 ISO：`dist/wfos-x64.iso`，2,799,616 B，sha256 `c50b5f4a0e7ff824c26ddb7ed859ba8fdb5f5ac0a313faeaca31a79bcb12f5d5`（即 `M:\WFOS\wfos-hda.iso`）。
- kernel.bin：576,304 B；WFS 内存盘：131,072 B（128 块×1024B）；`image.sig`：485 B。
- 内核装载 `0x100000`；页表 `0x2000000` 起 24 KB；内存盘 `0x2100000`；页池 `0x5000000` 起；`.bigbss` `0xE00000`。
- 显示：BIOS/QEMU SeaBIOS 2560×1600，QEMU OVMF 2048×2048；桌面双缓冲默认开启。
- 内置驱动 8 项 / 规划 2 项（WiFi、GPU）：`[drv] builtin=8 planned=2 owner_sig=1`。
- 商店目录 9 内置 / 1 WFA / 5 官网源：`[catalog] builtin=9 wfa=1 official=5 owner_sig=1`。
- 测试环境：QEMU 11.1.0 / SeaBIOS + OVMF / TCG（早期记录中的 7.2.22 已过时）。

## 已完成且已实测（2027-01-02）

- **持久化**：配置盘 v3（鼠标四项/首次设置/壁纸/任务栏名称/苹果模式/用户名/最多 5 条 WFA 登记）+ WFA 包体槽（5×64KB，写后回读校验/恢复/卸载擦除）；NVMe 配置盘读写与重启恢复；商店空盘安装→重启→已安装→无包体 ISO 从磁盘恢复并修复→卸载擦除。
- **输入**：PS/2 键鼠；UHCI + HID boot 键鼠（直连与 USB Hub 级联，Hub 最多两级）；USB 鼠标移动/双击、键盘 Win+Q 搜索输入实测；无 USB 时 PS/2 回退。
- **存储/驱动**：ATA/AHCI/IDE、NVMe（Admin/IO 队列、单扇区读写）、e1000/RTL8139、**Intel HDA 音频（CORB/RIRB + BDL DMA，启动三音提示音，WAV 录制验证 660/880/1320 Hz）**、ACPI 表发现（RSDP/RSDT/XSDT/MADT/HPET/MCFG；UEFI 传入 RSDP）、PCI 枚举与 BAR/IRQ 绑定；设置 → 设备与驱动。
- **签名**：WFA（`[wfa] 3 PASS / 0 FAIL`）、驱动清单、商店目录、系统镜像（UEFI 启动验签 `[uefi] image signature OK owner=1` + `[boot] uefi_verified=1`；内核/内存盘/非 owner 签名三组篡改均被拒绝且未启动）。
- **商店**：三层签名目录离线展示；文凡聊天 WFA 安装/升级/修复/卸载向导与包体持久化。
- **第一方应用**：桌面内置 11 项（2027-01-02 新增计算器/记事本；原 9 项设置/此电脑/文凡 OS/应用商店/文凡 Office/图片查看器/3D 演示/命令行/文凡安全）+ WFA 文凡聊天；商店目录仍为 9 内置/1 WFA/5 官网。
- **UEFI 启动**：OVMF 下 ACPI RSDP 由引导器传入；UEFI 签名启动回归通过。

## 未完成 / 边界（摘要）

- 国民级软件官网安装包适配：微信/QQ/WPS/钉钉/抖音**不能运行**，仅登记官网域名与“官网获取（适配中）”；无下载/安装/更新。
- 完整驱动框架：无 AML/ACPI 命名空间、IRP、PnP/电源、IOMMU、用户态驱动宿主；WiFi/GPU 未接入；仅 UHCI（无 EHCI/xHCI）；Hub 最多两级。HDA 仅 QEMU `hda-output` codec 拓扑，固定 48k/16-bit/立体声单次提示音，无通用 PCM/录音/音量/中断，真实 codec 会跳过。
- WFS 只读；配置/包体裸扇区无原子写/加密；安装器仍把配置盘列为候选。
- BIOS 路径不验签（`uefi_verified=0`）；UEFI 引导器自身未签名、未走 Secure Boot；无 TPM/回滚/吊销。
- 第一方截图/音乐播放器等未做（计算器/记事本已完成，见 `docs/evidence-calc-20270102/`、`docs/evidence-note-20270102/`）；真实硬件/VMware 全量回归未做。

## 证据索引

- 最终综合回归：`docs/evidence-final/`（`serial-final-bios.log`、`final-desktop.png`）
- 音频：`docs/evidence-hda/`（`hda-chime.wav`、`wav-analysis.txt`、设备页“内置 8 / 规划 2”、UEFI 签名与无 HDA 回归）
- 输入/USB：`docs/evidence-usb-hid/`
- 持久化：`docs/evidence-persist/`、`docs/evidence-wfa-persist/`、`docs/evidence-nvme/`
- 信任链：`docs/evidence-signing/`、`docs/evidence-uefi-boot/`、`docs/evidence-drivers/`
- 商店：`docs/evidence-store/`
- 旧轮次：`docs/evidence-mouse/`、`evidence-icons/`、`evidence-bsod/`、`evidence-2.1.x/` 等
