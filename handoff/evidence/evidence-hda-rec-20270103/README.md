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
