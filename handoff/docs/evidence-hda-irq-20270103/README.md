# Intel HDA 实际 PCI 中断（IRQ 11）+ 流完成 IRQ 实测（2027-01-03）

## 改动
- `kernel/src/entry.asm`：新增 `isr_irq_stub`（保存/恢复 rax,rcx,rdx,rsi,rdi,r8-r11，调用 `hda_irq_handler`，向从片 0xA0/主片 0x20 发 EOI）。
- `kernel/src/arch.rs`：新增 `enable_irq_line(irq)`：为 IRQ 安装 IDT 向量（0x20+irq），解除 PIC 级联 IRQ2（主片）与从片对应位屏蔽。
- `kernel/src/hda.rs`：
  - 初始化读取 PCI 配置 0x3C 中断线（QEMU PIIX 为 IRQ 11），调用 `arch::enable_irq_line`，日志 `[hda] irq line=0xb`。
  - 输出流 BDL 最后一项设置 IOC 标志，SD_CTL 开启 `RUN | IOCE` 并写 INTCTL 使能全局/流中断；`start_chime` 改为等待真实中断（最多 ~900 ticks），不再仅靠固定延时。
  - `hda_irq_handler`：读取 INTSTS 与 SD_LPIB，打印 `[hda] irq n=.. intsts=.. lpib=..`，清 SD_STS/INTSTS，关闭 INTCTL 防重复触发；`start_chime` 打印 `[hda] chime irq_seen=1 waited=.. ok=1`。
- 原有 HDA 音量/静音持久化、启动三音提示、设置页试听逻辑保留。

## 实测（PASS）
- 环境：QEMU 7.2.22 SeaBIOS TCG `-machine pc -m192 -nic none -vga std -display none`，`-audiodev wav,id=snd0,path=/tmp/hdairq.wav -device intel-hda,id=hda -device hda-output,audiodev=snd0,bus=hda.0`。
- SeaBIOS（`serial-seabios-hda-irq.log`）：`[hda] irq line=0xb`、`[hda] chime started ...`、`[hda] irq n=1 intsts=0x0000000080000010 lpib=0x...`、`[hda] chime irq_seen=1 waited=57 ok=1`、`[hda] ready=1`；桌面正常进入（无 IRQ 风暴/卡死）。WAV 0.6s、peak 11980 / RMS 6290（非静音）。
- OVMF（`serial-ovmf-hda-irq.serial`，q35 + HDA）：`[uefi] image signature OK owner=1 img_ver=2`、`[hda] irq line=0xb`、`[hda] irq n=1 intsts=0x80000010`、`[hda] chime irq_seen=1 waited=57 ok=1`、`[hda] ready=1`、`[kernel] desktop`；WAV peak 11980 / RMS 6286。
- 回归：
  - SeaBIOS 无盘无 HDA（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`。
  - OVMF 无 HDA（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=6df3cda8...`、`[wfs] write 3 PASS`、`[wfa] 3 PASS`、`[boot] uefi_verified=1`、desktop。
- 构建：kernel 626,368 B sha256 `6df3cda861940aa71a2d024e31ea2c66728c7145d2a08d01b385d8e1165cf4a2`；ramdisk 131,072 B sha256 `584bb564...`；ISO 2,934,784 B sha256 `bfc13b37c0c37161b6ad4d4f83a32ad46606f9652c35df534eb7781aa2d2df96`。

## 边界
- HDA 仍无录音/ADC 输入流/通用 codec 解析/多流；仅 QEMU `intel-hda` + `hda-output` 拓扑、48k/16-bit/stereo 单输出流；中断只在 QEMU PIIX 分配的 IRQ 11（PCI INTx，未启用 MSI/MSI-X；真实硬件 IRQ 路由/共享中断未验证）。
- `hda_irq_handler` 目前专门服务 HDA 单设备且第一/每次提示音完成即关闭 INTCTL；无中断共享/重入队列/中断风暴统计；未在真实硬件/VMware/OVMF 之外固件验证（QEMU SeaBIOS+OVMF 已测）。
- WAV 录制由 QEMU wav 后端输出；未做回放/录音闭环测试；新 ISO 仅在 `build/out/`（发布同步另见 evidence-release）。
