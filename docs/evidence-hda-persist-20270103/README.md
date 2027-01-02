# HDA 音量/静音持久化（配置盘 LBA4/5 双副本 + 重启恢复）实测（2027-01-03）

## 改动
- `kernel/src/persist.rs`：
  - 新增 `WFAUD001` 音频设置扇区：主副本 LBA4、备份 LBA5（配置盘原本空闲的 LBA4..15 段起始，避开 LBA0/3 配置、LBA1/2 记事本、LBA6..15、LBA16 起 WFA、LBA656 起用户区）。
  - 字段：magic 8B + version=1 + volume(0..4) + mute(0/1) + FNV 校验（前 20 字节）；`audio_load()` 先读 LBA4，损坏/无效回退 LBA5，返回 (vol,mute,copy)，无配置盘/无效时打印 `[audio] defaults vol=4 mute=0`；`audio_save()` 先写备份 LBA5 再写主 LBA4 并逐扇区回读校验。
- `kernel/src/hda.rs`：
  - 新增 `restore_settings(vol,mute)`（只设状态，若 READY 则 apply_amp，不反向保存）；`hda::init` 在 `apply_amp`/启动提示音前调用 `persist::audio_load()`，使首次提示音和增益使用上次设置。
  - `set_volume`、`volume_up`、`volume_down`、`toggle_mute` 在 `apply_amp` 后调用 `persist::audio_save()`。
- `kernel/src/desktop.rs` 现有设置页音量 +/- 与静音开关直接调用上述 API，无需改 UI。

## 实测（PASS）
- 环境：QEMU 7.2.22 SeaBIOS TCG `-machine pc -m 192 -nic none -vga std -display none`，1MB 配置盘（setup=1），`-audiodev wav,id=snd0,path=/tmp/au.wav -device intel-hda,id=hda -device hda-output,audiodev=snd0,bus=hda.0`；QMP 键盘打开设置 + PS/2 相对鼠标（Ctrl 涟漪串口坐标闭环定位）点击。
- 首次启动（`serial-save.log`）：`[hda] ready=1`、`[audio] defaults vol=4 mute=0`（5/5 未静音）；设置页点音量 `-` 两次 → `[hda] vol=3`、`[audio] saved vol=3 mute=0 dual=1`，`[hda] vol=2`、`[audio] saved vol=2 mute=0 dual=1`；点静音 → `[hda] mute=1`、`[audio] saved vol=2 mute=1 dual=1`；截图 `settings-changed.png` 显示 `3/5` 与静音开关状态。
- 重启同一配置盘（`serial-restore.log`）：`[audio] loaded vol=2 mute=1 copy=1`，随后 `apply_amp` 使用 payload `0xb0b0`（3/5+静音）并启动提示音；`[hda] ready=1`；截图 `settings-restored.png` 恢复到 `3/5` 与静音开启。
- 手工清零主副本 LBA4 后重启（`serial-fallback.log`）：`[audio] loaded vol=2 mute=1 copy=2`，从备份副本恢复成功。
- 回归（同一最终 ISO）：
  - SeaBIOS 无盘无网（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`。
  - OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=a2931d63...`、`[wfs] write 3 PASS`、`[wfa] 3 PASS`、`[boot] uefi_verified=1`、desktop。
- 构建：kernel 624,448 B sha256 `a2931d634ed5481a7c289b9ec3cb3ea76115e4e9b8bcb1fc583ff9428c8b1b91`；ramdisk 131,072 B sha256 `584bb56439d2c87c9294040af3bc211470e51d7c16091ad1c7771fe8666d7879`；ISO 2,932,736 B sha256 `42ca33b6a6d2b9a8cd1adc566598da18635c4008ed28ddaa942647b885553ed7`。

## 边界
- 仅持久化 HDA 输出音量档位(0..4)/静音；HDA 仍无录音、无实际中断处理、仅 QEMU `intel-hda` + `hda-output` codec 拓扑（NID2 DAC/NID3 line-out），无通用 codec 解析/其他格式/多流。
- 音频扇区为 FNV32 校验 + 双副本裸扇区，无加密/签名；双副本写入先备后主但极端两副本同时失败无事务保证；未测试真实硬件声卡。
- 配置盘需 ≥6 扇区（1MB 盘满足）；LBA4/5 现被音频设置占用，不再空闲；新 ISO 仅在 `build/out/`，未重发站点/Release。
