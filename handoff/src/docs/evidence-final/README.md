# 最终综合回归与 2.2 收尾（2027-01-02）

最终 ISO：`wfos-hda.iso`，sha256 `c50b5f4a0e7ff824c26ddb7ed859ba8fdb5f5ac0a313faeaca31a79bcb12f5d5`（2,799,616 B，kernel.bin 576,304 B），源码 `main` 最新提交（HDA 轮）。
环境：QEMU 11.1.0 / SeaBIOS / TCG，`-m 512 -vga std`，2560×1600；另用 OVMF + q35 做 UEFI 冒烟。

## 本轮做了什么

- 最终 BIOS 综合启动：最终 ISO + IDE 1 MB 配置盘（`cfg3.img`）+ e1000 + UHCI 默认自动 hub 拓扑（`-device piix3-usb-uhci -device usb-kbd -device usb-mouse`，不指定 port）+ Intel HDA + WAV 后端（`-audiodev wav,... -device intel-hda -device hda-output`），一次启动核对核心自检/驱动/商店/持久化/输入/音频日志。
- 最终 UEFI 签名启动回归（`docs/evidence-hda/serial-uefi-signed.log`）。
- Intel HDA 音频：`docs/evidence-hda/`（WAV 录制、峰值/RMS/分段频率分析、设备页“内置 8 / 规划 2”）。
- 交接包刷新：`M:\WFOS\handoff` 与 `M:\WFOS\handoff-2.2-20270102-hda.zip`（约 8.9 MB；zip 哈希见同名 `.sha256` 旁路文件）；仓库内 `handoff/` 同步刷新。
  - 新包结构：`src/`（main af3a154 源码快照，不含 build/out、target、owner-keys）、`docs/`（全部规范/证据/`2.2-交付与边界.md`）、`evidence/`（各轮证据副本）、`dist/`（最终 ISO + `SHA256SUMS.txt` + README）、`tests/`（SeaBIOS/OVMF 冒烟）、`tools/`、`vm/`、2.2 版顶层说明。
  - 不含 `账号.txt`、owner 私钥、真实令牌；仅含标注为开发测试的 `dev-signing-key.json`。
  - 交接包自检：`bash check.sh` → BUILD: YES / RUN: YES / VERSION: MATCH（`SHA256SUMS.txt` 改为 LF 后通过）；`tests/run_qemu_seabios.sh` → `PASS: 已进入桌面`；`tests/run_qemu_ovmf.sh`（补 QEMU 路径回退 + `-machine q35` 后）→ `PASS: OVMF 已进入桌面`。
- 最终状态文档：`docs/2.2-交付与边界.md`（逐项完成/部分/未做，明确“目标未全部完成”）。

## 最终 BIOS 综合日志（`serial-final-bios.log` 关键行）

```
[disk] kind=ide lba48=1 sectors=2048 unallocated=0
[cfg] mouse speed=1.0× natural=1 lines=3 ripple=1
[cfg] v3 loaded setup=1 wp=2 names=1 mac=0 wfa=0 user=wfos
[pkg] stored=0
[wfa] 3 PASS / 0 FAIL
[drv] builtin=8 planned=2 owner_sig=1
[boot] uefi_verified=0
[catalog] builtin=9 wfa=1 official=5 owner_sig=1
[pci] devices=8
[acpi] tables=4 xsdt=0 lapic=1 ioapic=1 iso=5 hpet=1 mcfg=0
[uhci] hub ports=0x0000000000000008
[uhci] hub port device=0x0000000000000001
[uhci] HID keyboard ready
[uhci] HID mouse ready
[uhci] kbd=1 mouse=1
[hda] codec vid/device=0x000000001af40012
[hda] chime started (48k/16/s2, tag=1)
[hda] ready=1
[drv] bound=4 pci=8
```

- `final-desktop.png`：启动进入桌面（配置盘 wp=2/names=1 恢复）。
- 说明：本次 `cfg3.img` 的 WFA 登记为 0，故 `[cfg] … wfa=0`、`[pkg] stored=0`；WFA 登记与包体持久化链路由 `docs/evidence-wfa-persist/` 单独实测覆盖。

## 覆盖到的能力（本轮综合回归 + 各证据目录）

- WFA 签名自检、驱动清单 owner 验签、商店三层目录 owner 验签。
- 配置盘 v3 读取；IDE/NVMe/AHCI 存储；e1000；ACPI；PCI 枚举与绑定（IDE + UHCI + e1000 + HDA，bound=4）。
- USB UHCI + HID 键鼠（hub 拓扑）枚举成功；无 USB 时 PS/2 回退（`serial-ps2-regression.log`）。
- UEFI 镜像签名验签启动（`docs/evidence-hda/serial-uefi-signed.log`）。
- WFA 包体持久化安装/重启/恢复/修复/卸载（`docs/evidence-wfa-persist/`）。
- 镜像篡改拒绝三例（`docs/evidence-uefi-boot/`）。

## 未覆盖 / 真实边界（不写完成）

- 官网软件（微信/QQ/WPS/钉钉/抖音）未适配、不能运行；只有目录登记。
- WFS 只读；配置/包体裸扇区无原子写/加密；BIOS 路径不验签；UEFI 引导器未签名、未走 Secure Boot；无 TPM/回滚/吊销。
- 完整驱动框架（AML/IRP/PnP/电源/IOMMU/用户态宿主）未做；WiFi/GPU 未接入；USB 仅 UHCI + 两级 hub；HDA 仅 QEMU hda-output + 固定格式启动提示音。
- 仅 QEMU 11.1.0 实测；真实硬件/VMware 未做全量回归。
