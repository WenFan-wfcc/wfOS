# xHCI 主机控制器 + USB HID 键鼠实测（2027-01-02 晚）

## 环境与构建
- QEMU 7.2.22 / SeaBIOS TCG：`-machine q35 -m 160 -nic none -cdrom wfos-x64.iso -boot d -display none -vga std -device qemu-xhci,id=xhci -device usb-kbd,bus=xhci.0 -device usb-mouse,bus=xhci.0`。
- 产物：kernel 607,456 B sha256 `88313040dbd7b6dfcc98b9dba166973528b225437dc41178f104df0b1d4d0aa6` / ISO `f8627e072a96cf01d52280e27c3f66c5fc4cffb7df2446e1c4cf6f40551beacc`。

## 改动（kernel/src/xhci.rs + uhci/main 接线）
- 新增 xHCI 驱动：PCI class 0C/03/30 查找、BAR0 MMIO、能力寄存器解析（CAplen/DBOFF/RTSOFF/MaxPorts/MaxSlots/CSZ=0）、控制器复位、DCBAAP/CONFIG/CRCR、事件环 + ERST（64 TRB）、命令环（Enable Slot/Address Device/Configure Endpoint）、端口上电/复位/速度读取。
- 设备枚举：控制传输（Setup/Data/Status TRB、EP0 环）Get Device Descriptor/Config Descriptor、Set Configuration、HID Set Protocol(boot)/Set Idle、Configure Endpoint（EP1 IN interrupt，DCI=3）、中断 IN Normal TRB 轮询；复用 UHCI 的 HID 报告解析（`uhci::feed_kbd_report`/`feed_mouse_report`）与共享键码队列/鼠标累计量。
- `uhci::poll()` 同时轮询 xHCI 事件；`uhci::hid_present()`/`take_mouse()` 合并 xHCI 输入与 UHCI；`main.rs` 在 `uhci::init()` 后调用 `xhci::init()`。

## 实测（PASS）
- 串口 `serial-xhci-ui.log`：
  - `[xhci] controller found`、`caplen=0x40`、`maxports=8`、`maxslots=32`、`csz=0`。
  - 端口 5/6 检测到设备：slot1 `proto=1`（键盘）`ep=1 maxp=8`；slot2 `proto=2`（鼠标）`ep=1 maxp=4`；`[uhci] kbd=1 mouse=1`（合并标志）并进入 `[kernel] desktop`。
  - 键盘：首次开机向导输入 `wfos`、Esc/Enter 均经 xHCI HID 报告到达（串口 `[uhci] key report ...`；`xhci-desktop.png` 显示已进入桌面）；Win+Q 搜索 `calc` 键报告到达（`mod=08/keys=14...` 等）。
  - 鼠标：8 次 QMP 相对移动后串口 `[uhci] mouse report btn=00 dx=14 dy=0a`，截图 `xhci-mouse-moved.png` 光标相对 `xhci-desktop.png` 明显移动。
- 回归：
  - 纯 UHCI 启动（`-machine q35 -device piix3-usb-uhci,id=uhci -device usb-kbd,bus=uhci.0 -device usb-mouse,bus=uhci.0`）：`serial-uhci-regression.log`：`[uhci] HID keyboard ready`、`HID mouse ready`、`[uhci] kbd=1 mouse=1`、进入 desktop；未出现 xHCI。
  - OVMF 无 xHCI 冒烟：`uefi-smoke.serial`：`[uefi] image signature OK owner=1 img_ver=2`、`[wfa] 3 PASS / 0 FAIL`、`[boot] uefi_verified=1`、`[kernel] desktop`。

## 边界
- 仅 QEMU `qemu-xhci` 根端口直连 USB HID（键盘/鼠标）实测；不支持 xHCI Hub/复合设备/热插拔/等时/多配置/错误恢复；仅轮询（无中断）。
- 传输/命令环未实现 Link TRB 回绕（大环 64/128 项，超出后行为未验证）；未在 PCI 设备页登记绑定类型（未 mark_bound）。
- 未实现 EHCI；未测真实 xHCI 硬件/VMware；HID 仅 boot 协议；USB3/SuperSpeed 设备未测。
