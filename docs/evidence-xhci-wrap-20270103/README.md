# xHCI 环形队列 Link TRB 回绕修复 + 长输入回归（2027-01-03）

## 改动（kernel/src/xhci.rs）
- `ring_push` 修正 xHCI 规范要求：每个命令/控制/中断传输环保留末项为 **Link TRB**（Type=6、TC=1、参数指向环首）。
  - 入队到达可用末项后写入 Link TRB（周期位与刚入队项一致）、fence、再回绕到索引 0 并翻转生产周期；避免控制器越过环尾顺序读入相邻内存。
  - 命令环（64 项）、控制环（64 项）、HID 中断环（128 项）共用该实现，全部获得回绕能力。
  - 回绕时串口打印 `[xhci] ring wrap`。
- 事件环 `next_event` 在 64 项回绕时增加诊断日志 `[xhci] evt wrap`（原已有 ERDP 更新与周期翻转逻辑）。
- 未改 USB 枚举/控制传输/HID 报告解析/鼠标键盘接线。

## 实测（PASS）
- 环境：QEMU 7.2.22 / SeaBIOS TCG，`-machine pc -m 192 -nic none -vga std -display none`，1MB 配置盘（`WFCFG001` setup=1，跳过欢迎），`-device qemu-xhci,id=xhci -device usb-kbd,bus=xhci.0 -device usb-mouse,bus=xhci.0`；QMP 键盘自动化。
- 枚举日志：`[xhci] init done`、`[uhci] kbd=1 mouse=1`（slot1 键盘、slot2 鼠标）。
- 关闭开发者计划后，QMP 连续发送 80 次 `a` 键按下/抬起（约 160 条 HID 报告，超过 128 项中断环与 64 项事件环容量）：
  - 串口出现 `[xhci] ring wrap`（传输环回绕）与 `[xhci] evt wrap`（事件环回绕），随后打开搜索/记事本又触发事件环回绕；无 `[xhci] irq event cc`、`ctrl event`、`timeout` 等错误。
- 回绕后继续发送 `Win+Q` → `note` → Enter：成功打开记事本窗口（截图 `xhci-after-wrap-notepad.png`），证明传输/事件环回绕后键盘输入仍正常。
- 串口证据：`serial-xhci-wrap.log`（含 `ring wrap`/`evt wrap` 行与后续 Win+Q 触发的输入路径）。
- 回归（同一最终 ISO）：
  - SeaBIOS 无盘无网（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`。
  - OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=d48140ea...`、`[wfs] write 3 PASS`、`[wfa] 3 PASS`、`[boot] uefi_verified=1`、desktop。
  - 纯 UHCI（`serial-uhci-regression.log`）：`[uhci] HID keyboard ready`、`HID mouse ready`、`kbd=1 mouse=1`、desktop（无 xHCI 时路径不受影响）。
- 构建：kernel 623,168 B sha256 `d48140eaa56379371b6f483a8bfd279aa9712ec08c8ddbb7e1528b9d032be795`；ramdisk 131,072 B sha256 `584bb56439d2c87c9294040af3bc211470e51d7c16091ad1c7771fe8666d7879`；ISO 2,932,736 B sha256 `735296e40828602d727aad93a5f8de6bf663542529cc547e6b97e5444ea9ff57`。

## 边界
- 本次实测覆盖 **HID 中断传输环（slot1 键盘，128 项）与事件环（64 项）** 的实际回绕；命令环/控制环使用同一 `ring_push` 实现已修复，但未在本轮用 >63 次枚举命令/控制传输单独压测。
- 日志 `[xhci] ring wrap` / `[xhci] evt wrap` 每次回绕打印，长会话会有少量串口输出（仅诊断用途）。
- 仍未支持 xHCI Hub/复合设备/热插拔/等时/多配置/错误恢复、USB3/SuperSpeed、真实硬件/VMware/EHCI；未在 PCI 设备页登记绑定；新 ISO 仅在 `build/out/` 未重发站点/Release。
