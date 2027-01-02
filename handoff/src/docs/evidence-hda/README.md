# Intel HDA 音频驱动（2027-01-02）

最终 ISO：`wfos-hda.iso`，sha256 `c50b5f4a0e7ff824c26ddb7ed859ba8fdb5f5ac0a313faeaca31a79bcb12f5d5`（2,799,616 B，kernel.bin 576,304 B）。
环境：QEMU 11.1.0 / SeaBIOS / TCG，`-m 512 -vga std`；HDA 用 `-audiodev wav,id=snd0,path=... -device intel-hda,id=hda -device hda-output,audiodev=snd0,bus=hda.0`。

## 做了什么

- 新增 `kernel/src/hda.rs`：
  - PCI 找 class `04/03`（QEMU `intel-hda` `8086:2668`），启用 Memory Space + Bus Master。
  - 控制器复位（GCTL reset 置 1 再清 0）、关闭中断、等待 codec（STATESTS）。
  - CORB/RIRB 命令环（256 项，轮询响应，无中断）：`verb()` 发送 HDA verb 并等待 RIRB 写指针变化。
  - 读取 codec Vendor/Device（QEMU hda-output 为 `0x1af4:0x0012`），验证 NID2 为 DAC（widget type 0）、NID3 为 pin（type 4）。
  - 配置 DAC：上电 D0、输出音量 0x4A（不静音）、stream tag 1/channel 0、格式 `0x0011`（48 kHz / 16-bit / 立体声）；pin NID3 输出使能（`OUT_EN`）。
  - 生成 0.6s 三音提示音（660/880/1320 Hz，各 0.2s，10ms 起音/40ms 收尾，8-bit 正弦查表→16-bit 立体声），静态缓冲 115,200 B，按 4KB 分 29 个 BDL 条目；输出流基址按 `0x80 + 0x20*(ISS+0)`（QEMU ISS=4 → 0x100）。
  - 流复位 → 设 CBL/LVI/BDL/FMT → `tag=1 | RUN` 启动 → 延时 720ms → 读 LPIB → 停止。启动时播放一段提示音；`pci::mark_bound(..., DRV_HDA)`。
- 接入：`main.rs` 调用 `hda::init()` 并输出 `[hda] ready=0/1`；`pci.rs` 新增 `DRV_HDA` 与 class 04/03 匹配“Intel HDA 音频”；设备页已绑定显示“Intel HDA 音频”；`drivers/builtin.txt` 把 `audio-hda` 改为 **内置**，清单变为 **内置 8 项 / 规划 2 项**（规划：WiFi、GPU 加速）。

## 实测

### 1) 枚举与绑定（全功能启动）

串口 `serial-hda.log` 关键行：

```
[drv] builtin=8 planned=2 owner_sig=1
[uhci] kbd=1 mouse=1
[hda] gcap=0x0000000000004401
[hda] statests=0x0000000000000001
[hda] codec vid/device=0x000000001af40012
[hda] nid2 type=0x0000000000000000
[hda] nid3 type=0x0000000000000004
[hda] chime started (48k/16/s2, tag=1)
[hda] chime done lpib=0x0000000000007084
[hda] ready=1
[drv] bound=4 pci=8
```

- `02-device-page.png`：设置 → 设备与驱动显示“内置 8 项 · 规划中 2 项”；“Intel HDA 音频 内置”；PCI 设备 8 个、已绑定 4 个，`8086:2668 Intel HDA 音频` 绿点（`IRQ11 BAR0 febf0000`），同时 `8086:7020 USB UHCI + HID` 也已绑定。
- `01-desktop.png`：启动后桌面正常。

### 2) 音频内容验证（WAV 后端）

`hda-chime.wav`（QEMU wav 后端输出，44.1 kHz 重采样/16-bit/立体声）与 `wav-analysis.txt`：

```
file_bytes: 132348  fmt: (1, 2, 44100, 176400, 4, 16)
data_bytes: 132304  samples: 66152  peak: 11980  rms: 6382.9  nonzero: 66136
t=0.0s rms=6663 approx_freq≈655Hz
t=0.1s rms=5905 approx_freq≈660Hz
t=0.2s rms=6660 approx_freq≈875Hz
t=0.3s rms=5903 approx_freq≈880Hz
t=0.4s rms=6648 approx_freq≈1315Hz
t=0.5s rms=5892 approx_freq≈1320Hz
```

- 非零采样 66,136 / 66,152，峰值 11,980（约 -8.7 dBFS），RMS ≈ 6,380；三段过零估算频率与设计的 660/880/1320 Hz 一一对应，证明不是静音/直流/错误采样率。
- WAV 文件大小 132,348 B（0.75s 立体声 44.1k），QEMU 的 wav 后端未回填 data 长度（header 声明 0），分析按原始 PCM 字节解读。

### 3) 回归

- 无 HDA 的默认 BIOS 启动：`[hda] ready=0`、`[drv] builtin=8 planned=2 owner_sig=1`、`[cfg] v3 loaded …`、`[wfa] 3 PASS`、`[drv] bound=2 pci=6`（IDE+e1000），不影响启动。
- UEFI 签名启动（最终内核）：`[uefi] image signature OK owner=1 kernel_sha256=60d61b17…`、`[boot] uefi_verified=1`、`[drv] builtin=8 planned=2 owner_sig=1`。
- 全功能启动同时覆盖：UHCI 默认 hub 键鼠（`kbd=1 mouse=1`）、IDE 配置盘 v3 恢复、e1000、HDA 提示音。

## 边界 / 未完成

- **仅验证 QEMU `intel-hda` + `hda-output` codec**（Vendor `0x1af4`，NID2 DAC → NID3 line-out）；真实机器/其他 codec（Realtek/Conexant 等）拓扑不同，当前会因 vendor/拓扑检查跳过。
- 固定 48 kHz / 16-bit / 立体声；无音量/静音运行时接口、无录音（ADC）、无 hda-duplex/micro、无多 codec、无 HDMI/DP 音频、无热插拔/插孔检测。
- 轮询 CORB/RIRB/流状态，无中断；只启动时播放一段固定提示音，没有通用 PCM 播放 API/设备文件；无暂停/定位/循环控制。
- 启动提示音会增加约 0.7 秒启动时间；QEMU 无 `-audiodev` 时仍会初始化并尝试播放（后端为默认），无声卡环境 `[hda] ready=0` 直接跳过。
- 只实测 QEMU 11.1.0 + SeaBIOS；未测 UEFI+HDA、真实硬件声卡或 VMware。
