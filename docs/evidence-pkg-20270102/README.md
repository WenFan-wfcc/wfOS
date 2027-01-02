# WFA 包体区崩溃安全改进与多槽回退实测（2027-01-02 晚）

## 改动（kernel/src/persist.rs）
- `pkg_save` 改为提交式写入：
  1. 扫描现有槽位/空槽与最大 generation；优先选择空槽作为 target。
  2. 先写数据区并逐扇区回读校验（此阶段旧头仍指向旧包，崩溃不破坏旧包）。
  3. 再写头部 `WFPK0001`（含长度/id/名称/原文件名/SHA-256/新增 `gen@180`）并回读校验作为提交点。
  4. 提交成功后擦除旧槽头部；若崩溃发生在提交与擦旧之间，加载端按 generation 选最新有效包。
  5. 无空槽时才原地覆盖旧槽（仍先数据后头，极端同槽更新窗口非原子）。
  6. 日志 `[pkg] saved slot=N gen=G len=... verify=1 name=...`、`[pkg] old slot erased=N`。
- `pkg_load_named`：扫描全部槽位；坏 SHA 槽打印 `[pkg] slot hash mismatch, skipped` 并继续，不再遇到第一个坏槽就失败；在所有有效匹配中选 `gen` 最大者（同 gen 选较大槽号）。
- `pkg_erase`：清零该 id 在全部槽位的头部（兼容双副本残留）。

## 实测（PASS：多槽损坏回退）
- 构建：kernel 601,808 B sha256 `2f799ed6b495911a0faecd797890d110b59cf01248f2df09187aa6c84915d0b6`；普通 ISO 2,824,192 B sha256 `c68bfffad26f252a050857bee06e1bb37835365284646f51140be78e07853489`。
- 用 `WFOS_NO_CHAT_PKG=1` 构建不含聊天 WFA 的 ramdisk 测试 ISO（复制到 /tmp 使用，测试后恢复普通构建）。
- 构造 1MB 配置盘（v3 setup=1、wfa 登记 wfc.chat，LBA0/LBA3 双副本）与 3 个 WFPK 槽：
  - slot0：有效旧包 gen=1；
  - slot1：头/文件名相同、data 被翻转 1 字节、gen=2（模拟写到一半/坏包）；
  - slot2：有效新包 gen=3。
- 启动 no-pkg ISO + 该配置盘（SeaBIOS `-m160 -nic none`）：`[pkg] stored=3`；Ctrl+Alt+W 打开文凡聊天 WFA 时串口：
  - `[pkg] slot hash mismatch, skipped`（slot1 被跳过）
  - `[wfa] package restored from config disk slot=2 gen=3 len=3214 name=文凡聊天-1.0.0.wfa`
  - 界面 `pkg-restored-wizard.png` 正常打开升级/修复/卸载页，说明选择了最新的有效槽。
- OVMF 冒烟（普通 ISO）：`[uefi] image signature OK owner=1 kernel_sha256=2f799ed6...`、`[wfa] 3 PASS / 0 FAIL`、`[boot] uefi_verified=1`、`[kernel] desktop`。

## 追加实测（PASS：新写入/更新 commit-last + 擦旧槽）
- 普通 ISO + 空白 1MB 配置盘：完成首次设置后 Ctrl+Alt+W 打开聊天 WFA，Enter×3 进入安装（WFA 进度页全屏重绘较慢，需等待约 15s）：串口 `[pkg] saved slot=0 gen=1 len=3214 verify=1 name=文凡聊天`、`[cfg] saved ... wfa=1 dual=1`；检查磁盘 slot0 存在 gen=1。
- 同一配置盘重启（`[pkg] stored=1`）：Ctrl+Alt+W 进入已安装选择页 → 按 `r` 选择修复 → Enter 走完向导（等待 18s）：串口 `[pkg] old slot erased=0`、`[pkg] saved slot=1 gen=2 len=3214 verify=1`、`[cfg] saved ... wfa=1 dual=1`；检查磁盘 slot0 已清零、slot1 gen=2 有效。
- 加上前述坏 SHA 槽跳过/选最高 gen 的恢复测试，WFA 包体区新写/更新/回退路径均已实测。
### 边界/未完成
- `pkg_erase` 全槽擦除已在修复更新时验证旧槽擦除；完整卸载路径未在本轮重跑（既有证据 `docs/evidence-wfa-persist/` + 新逻辑）。
- 无空槽同槽原地覆盖仍非原子；5 槽×64KB 裸扇区；无目录/文件系统/加密/签名（仍依赖 WFA owner 签名+头 SHA）；卸载只清头不擦数据区。
- WFA 包体槽仍固定 5×64KB 裸扇区，无目录/文件系统/加密/签名（安全仍依赖 WFA owner 签名与头 SHA-256）；卸载仍只清头部不擦数据区。
- 新 ISO 只在 build/out，未重发站点/Release。
