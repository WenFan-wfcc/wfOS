# WFA 包体第 6 暂存槽：5 主槽全满时更新不再原地覆盖（2027-01-03）

## 改动（kernel/src/persist.rs）
- 在配置盘用户文件区之后新增可选 **第 6 WFA 槽（LBA 1170..1297，64KB）**：`PKG_EXTRA_LBA=1170`，与主 5 槽（LBA 16..655）、用户数据槽（656..1167）、用户元数据（1168/1169）不重叠。
- `pkg_nslots(d)`：配置盘 ≥ 1170+128=1298 扇区（1MB 盘为 2048）时使用 6 槽，否则保持原 5 槽；`pkg_lba(slot)` 对 slot>=5 映射到额外槽。
- `pkg_save`、`pkg_load_named`、`pkg_erase`、`pkg_count` 全部扫描 `pkg_nslots` 个槽位。
- 效果：1MB 配置盘即使 5 个主槽全被占用，更新包时优先把新数据写入空闲第 6 槽 → 写有效头（gen=max+1）并回读校验 → 再擦除旧槽头；不再出现“无空槽只能覆盖旧槽数据”的非原子窗口。额外槽成为新包槽后，下一轮更新会复用被擦除的旧主槽。

## 实测（PASS）
- 环境：QEMU 7.2.22 SeaBIOS TCG `-machine pc -m 192 -nic none -vga std -display none`，1MB 配置盘，QMP 键盘自动化。
- 构造配置盘（v3 setup=1、wfa 登记 `wfc.chat`，LBA0/3 双副本）与 **5 个主槽全部填满有效包**（同一官方构建 `文凡聊天-1.0.0.wfa` 3214B，gen=1..5，SHA 匹配）。
- 首次启动：串口 `[pkg] stored=5`；`Ctrl+Alt+W` 打开已安装向导（`wizard-installed.png` 显示升级/修复/卸载），按 `r` 选择修复后连续 Enter 完成 5 页向导（约 24s 进度页）：
  - 串口 `[pkg] old slot erased=4`、`[pkg] saved slot=5 gen=6 len=3214 verify=1 name=文凡聊天`、`[cfg] saved ... wfa=1 dual=1`（`serial-update.log`）。
  - 磁盘检查（`slots-after-update.txt`）：slot0..3 仍为 gen1..4、**slot4 头已清零**、**slot5 有效 gen=6**，证明新包写入额外槽而非覆盖旧主槽。
- 用同一 `WFOS_NO_CHAT_PKG=1` 临时测试 ISO（不含内置聊天 WFA，仅用于测试、未入库/未发布）+ 更新后的配置盘重启；`Ctrl+Alt+W`：
  - 串口 `[pkg] stored=5`、`[wfa] package restored from config disk slot=5 gen=6 len=3214 name=文凡聊天-1.0.0.wfa`（`serial-restore-nopkg.log`）；界面 `wizard-restored-slot5.png` 正常打开已安装向导，证明额外槽可被加载端识别并优先选中更高 gen。
- 回归（普通最终 ISO）：
  - SeaBIOS 无盘无网（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`。
  - OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=f3c972d2...`、`[wfs] write 3 PASS`、`[wfa] 3 PASS`、`[boot] uefi_verified=1`、desktop。
- 构建：kernel 623,328 B sha256 `f3c972d2a2bead0fb4d117c69e3bd32472d57c6b6d1c2e11044d1b6fef074bf3`；ramdisk 131,072 B sha256 `584bb56439d2c87c9294040af3bc211470e51d7c16091ad1c7771fe8666d7879`；ISO 2,932,736 B sha256 `115360df17b0833e1a05b4e5a5ef2d69a851d8bf04ab2691c365c7b264e9a7ae`。

## 边界
- 配置盘需 ≥1298 扇区（1MB 盘满足）才有第 6 暂存槽；更小配置盘仍只有 5 槽并回退原同槽覆盖行为（非原子窗口保留）。第 6 槽也被占用（存在 6 个不同包槽且无空槽）时同样回退同槽覆盖。
- 额外槽为固定裸扇区，无目录/加密/签名；安全仍依赖 WFA owner 签名 + 包体 SHA-256；旧槽只擦头部不擦数据区；测试用 no-pkg ISO 仅临时产物，未入库/未发布。
- 回归未重跑完整 WFA 首次安装/卸载 UI 全流程（已有 `docs/evidence-pkg-20270102/` 与既有证据）；新 ISO 仅在 `build/out/` 未重发站点/Release。
