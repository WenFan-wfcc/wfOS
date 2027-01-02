# 配置盘 LBA0/LBA3 双副本 + 安装器自动排除配置盘 证据（2027-01-02 晚）

## 环境与构建
- QEMU 7.2.22 / SeaBIOS TCG，1 MB 全零 raw 配置盘（`-drive file=cfg_test.img,format=raw,if=ide,index=0,media=disk`），`-m 160 -nic none -vga std -gdb 1235 -qmp 4470`。
- 产物：kernel 598,424 B（sha256 `50e94333e3e354c12ae2c446d023c6ff3a97a2c75da4f9f79fd874264a4e63f1`），ISO 2,822,144 B（sha256 `aeffa4d149d3a57bbae5fbef593f5069840b6537086a8333a7b09f2115034cb4`）。

## 改动
- `kernel/src/main.rs::probe_disk`：若主盘 LBA0 带 `WFCFG001` 魔数，或全零且 ≤4096 扇区小盘，则识别为配置盘并**从安装器候选排除**（串口 `[disk] ... config-disk excluded from installer`，`[inst] disk_n=0 inst=0`），直接进入首次欢迎/桌面流程；带分区/大容量非配置盘仍进入安装位置页。
- `kernel/src/persist.rs`：
  - 配置扇区双副本：保存先写备份 LBA3 并回读校验，再写主 LBA0 并回读校验（`[cfg] saved ... dual=1`），不占用 LBA1/LBA2 记事本双副本与 LBA16 起 WFA 槽。
  - 启动读取主 LBA0；若魔数/版本/FNV 校验失败，自动回退读 LBA3 备份（串口 `[cfg] primary invalid, loaded backup LBA3`），随后按 v1/v2/v3 正常恢复设置。

## 实测（PASS）
1. 全新 1MB 空白配置盘首启（Esc 关闭开发者计划后）：不再出现安装位置页，直接显示欢迎页 `cfg-first-welcome.png`；输入 `wfos` → EULA 同意 → 桌面 `cfg-first-desktop.png`；串口 `config-disk excluded`、`[inst] disk_n=0 inst=0`、`[cfg] saved setup=1 ... dual=1`。
2. 同一配置盘重启（仅 Esc 关弹窗，无需按 `2`）：`[cfg] v3 loaded setup=1 ... user=wfos`、`[inst] disk_n=0 inst=0`，直接进入桌面 `cfg-reboot-desktop.png`。
3. 人为将主副本 LBA0 清零后重启：串口 `[cfg] primary invalid, loaded backup LBA3` + `[cfg] v3 loaded setup=1 ... user=wfos`，直接进入桌面 `cfg-fallback-desktop.png`。
4. 日志：`serial-first.log`、`serial-reboot.log`、`serial-fallback.log`；OVMF 冒烟 `uefi-smoke.serial`（`[uefi] image signature OK owner=1`、`[boot] uefi_verified=1`、desktop）。

## 边界
- 仅识别 ATA 主盘（`ata::probe(true)`）；空白小盘一律视为配置盘（若确实想装到 ≤2MB 空盘需先写入非空分区表或换盘）；配置/记事本均为 FNV 校验而非签名/加密。
- 新 ISO 仍只在 `build/out/`，未重发 dist/handoff/dist/下载站/Release。
