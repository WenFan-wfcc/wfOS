# HDA 音量/静音/试听重放 实测（2027-01-02 晚）

## 环境与构建
- QEMU 7.2.22 / SeaBIOS TCG：`-m 160 -nic none -vga std -gdb 1235 -qmp 4470` + `-audiodev wav,id=snd0,path=/tmp/hda_ui.wav -device intel-hda,id=hda -device hda-output,audiodev=snd0,bus=hda.0`。
- 产物：kernel 600,448 B（sha256 `9266732e8a07ab4eecb0d2391c2ceef0fb075e6552c2d567cd192037467987a6`），ISO 2,824,192 B（sha256 `22a5f94e9ff87082ffab776212bfe4aa1a4c182fd64a3cd6f08717b94e41c5c0`）。

## 改动
- `kernel/src/hda.rs`：新增运行时音量/静音接口 `volume_up/down`（5 档 gain 0x10/0x20/0x30/0x3A/0x4A）、`toggle_mute`（Set Amp Gain/Mute bit7 静音）、`set_volume`、`play_chime()` 重放；启动默认 5/5 不静音；`[hda] amp payload=...` / `[hda] replay=1` / `[hda] chime done lpib=...` 日志。
- `kernel/src/desktop.rs` 设置→系统页新增「音频（Intel HDA）」卡片：输出音量 1/5–5/5 与 -/+ 按钮、静音开关、试听提示音按钮；无 HDA 时显示未检测到受支持 codec。

## 实测（PASS）
- 打开设置（Win+I）见 `hda-settings.png`（默认 5/5、未静音）；点击音量 - 两次：串口 `amp payload=0xb03a vol=3`、`amp payload=0xb030 vol=2`（界面显示 3/5），点击试听：`[hda] chime replay` / `replay=1`；点击静音：`amp payload=0xb0b0 mute=1`，再试听；界面 `hda-muted.png` 显示 3/5 + 静音开启。
- WAV 分析（`hda-volume-mute.wav` / `wav-analysis.txt`）：
  - 启动默认 5/5(gain 0x4A)：peak=11980，rms=6300.2
  - 重放 3/5(gain 0x30)：peak=7761，rms=4128.4（幅度随增益下降）
  - 静音重放：peak=0，rms=0.0（从 3.05s 起全零，完全静音）
- OVMF 冒烟 `uefi-smoke.serial`：`[uefi] image signature OK owner=1 kernel_sha256=9266732e...`、`[wfa] 3 PASS / 0 FAIL`、`[boot] uefi_verified=1`、`[kernel] desktop`。

## 边界
- 仍仅 QEMU `intel-hda` + `hda-output`（vendor 0x1af4，NID2 DAC→NID3 pin）；真实 codec 仍跳过；固定 48k/16-bit/立体声；无录音 ADC/中断/通用 WAV 文件播放/多流/暂停定位；音量/静音不持久化（重启恢复 5/5 不静音）。
- 新 ISO 未重发站点/Release。
