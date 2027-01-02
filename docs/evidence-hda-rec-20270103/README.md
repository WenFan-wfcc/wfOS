# Intel HDA 录音采集流（hda-duplex ADC）+ 拓扑扫描实测（2027-01-03，部分完成）

## 改动（kernel/src/hda.rs）
- 新增 codec widget 扫描：`verb(0x000F0004)` 取 node count/start（QEMU hda-duplex 返回 `0x00010001`），遍历 NID 读取 Audio Widget Capabilities（param 0x09），识别 ADC(type=1) 与输入 pin(type=4 且非输出 pin NID3)。
- 新增 `record_selftest(base)`：对 ADC/输入 pin 上电，输入 pin `SET_PIN_WIDGET_CONTROL=0x20`，ADC 流标签 2/通道 0 + 48k/16bit/stereo；使用输入流描述符 0（base+0x80）配置 4KB BDL/`SD_CTL=(2<<20)|RUN`，采集约 220ms 后读取 LPIB 与缓冲区并停止流，打印 `[hda] rec adc=.. pin=.. lpib=.. ctl=0x.. nonzero=..`。
- 原有 HDA 输出、PRIRQ 11 完成中断、音量/静音持久化保持不变；`hda-output` codec 无 ADC 时打印 `record skipped: no ADC/input pin in topology`。

## 实测结果（PASS=采集流启动；非静音音频未验证）
- 环境：QEMU 7.2.22 SeaBIOS TCG `-machine pc -m192 -nic none -vga std -display none`，`-device intel-hda,id=hda -device hda-duplex/hda-output`。
- hda-duplex + `-audiodev none`（`serial-duplex-none.log`）：
  - `codec vid/device=0x1af40022`、`codec nodecount=0x00010001`、`adc nid=0x4`、`input pin=0x5`；
  - 输出提示音正常 IRQ：`[hda] irq n=1 intsts=0x80000010`、`irq_seen=1 waited=57 ok=1`；
  - 录音采集流：`[hda] rec adc=4 pin=5 lpib=616 ctl=0x20200002 nonzero=0`：输入流启动且 LPIB 前进 616 字节，但 `-audiodev none` 输入为静音（缓冲 4096 字节全 0）。
- hda-duplex + `-audiodev wav`（`serial-duplex-wav.log`）：QEMU 报 `audio: Failed to create voice 'adc'`，`rec ... lpib=0`，wav 后端不支持本环境 capture；因此**未验证非静音真实音频输入**（云服务器无 ALSA/Pulse 输入设备）。
- hda-output 回归（`serial-output-codec.log`）：`adc nid=0`、`record skipped: no ADC/input pin in topology`；输出提示音 IRQ/启动正常，`[hda] ready=1`。
- 无盘/无 HDA 回归：
  - SeaBIOS（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`。
  - OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=e7fadc79...`、`[wfs] write 3 PASS`、`[wfa] 3 PASS`、`[boot] uefi_verified=1`、desktop。
- 构建：kernel 627,296 B sha256 `e7fadc79ee0bcc5085e9815e9423fe13cae6f37183b9f270d4b3778effa2af96`；ramdisk 131,072 B sha256 `584bb564...`；ISO 2,936,832 B sha256 `3fed86a50a72a4bad06063c4e265ad56e5fcc0f54fb33b8de9a40c954b640013`。

## 边界
- **录音为部分完成**：实现了 QEMU hda-duplex 拓扑发现、ADC/输入 pin 上电与配置、输入流 DMA 与 LPIB 验证；但当前云环境无可用 capture 音频后端（none 只产生静音、wav 报无法创建 adc voice），未验证真实麦克风/非静音音频采样、输入增益/混音/多通道选择、录音文件导出/UI/回放，也未在真实硬件/VMware 验证。
- `record_selftest` 仅启动时做一次 220ms 静音采集自检并打印串口；无用户态录音 API/应用；无录音设备热插拔/格式切换/错误恢复。
- 仍无通用 HDA codec 拓扑解析（只识别 ADC/输入 pin 的类型；依赖 QEMU hda-duplex 拓扑），无多流/录音中断（仅输出流使用 IRQ 11）。

---

## 追加实测（2027-01-03）：ALSA Loopback 注入下的非静音真实采集（PASS）

- 环境补充：本机存在 snd-aloop（`/proc/asound/cards` 卡1 `Loopback`）；用 `HOME=/tmp/alsahome` 给 QEMU 提供私有 `.asoundrc`（`playback=plughw:Loopback,0,0`、`capture=plughw:Loopback,1,0`，见 `asoundrc`），不影响系统默认 ALSA 配置。
- 运行 `feeder.py` 通过默认播放 PCM 向 Loopback0 连续写入 48k/16bit/立体声±15000 方波（8s），同时 QEMU 以 `-audiodev alsa,id=snd0 -device intel-hda -device hda-duplex,audiodev=snd0` 启动；采集缓冲扩大到 131,072 B。
- 串口（`serial-duplex-alsa-loopback-nonzero.log`）：
  - `adc nid=4`、`input pin=5`、`adc connlen=1`、`adc conn0=5`、`pin caps=0x20`；
  - `[hda] rec adc=4 pin=5 lpib=54292 ctl=0x20200002 nonzero=131004 peak=32715`；
  - 缓冲中 131,004/131,072 字节非零、峰值 32715，证明 ADC 输入流实际采到了 ALSA Loopback 回环的非静音音频（不是静音/全零）。
  - 注：feeder 占用 Loopback 播放端时 QEMU 输出提示音无法占线，日志 `chime irq_seen=0 waited=90`（超时不影响采集验证）；HDA 输出 IRQ 已由 hda-output 无 feeder 场景单独验证。
- 最终构建（普通 hda-output 回归）：
  - `serial-output-codec.log`：无 ADC → `record skipped`，输出 IRQ `irq_seen=1 waited=57 ok=1`，WAV 0.6s peak 11980/RMS 6288；
  - SeaBIOS 无盘 `[wfs] write 3 PASS`、`[tls] san PASS`、`[wfa] 3 PASS`、desktop；
  - OVMF `kernel_sha256=2a241393...`、`uefi_verified=1`、desktop。
- 最终构建：kernel 628,064 B sha256 `2a24139398f07ffe8cf64b83bec08216b1458efe1b3cd3a0752a170e0d73b7b8`；ISO 2,936,832 B sha256 `920916c83453dd35c25bb009c145f4d6b59e2062b872b3b9b36f3a297418df7d`。

### 最终边界（更新）
- 已实测非静音采集波形（ALSA Loopback 注入，缓冲区 peak=32715/nonzero=131004）；但**未测试真实麦克风/真实硬件、录音文件导出/保存、录音 UI、回放、录音增益/混音/多通道选择、录音中断（当前仅输出流 IRQ）**；采集自检仅在启动时运行约 300ms，无用户态录音 API。
- QEMU `wav` 后端仍无法创建 adc voice；非静音验证依赖宿主 snd-aloop + 私有 asoundrc 注入；`hda-duplex` 输出提示音与外部占用 Loopback 播放端存在抢占用例（feeder 运行时 chime 超时）。
