# EHCI 主机控制器 + 根端口 HID 键鼠（QEMU usb-ehci）实测（2027-01-03）

## 改动（kernel/src/ehci.rs + 接线）
- 新增 `ehci.rs`：PCI class 0C/03/20 查找、BAR0 MMIO、caplen/op 基址、hcsparams ports、复位 HCRESET、CONFIGFLAG、异步调度表（circular QH head H=1 + CTRL/KBD/MOUSE QH + Link Pointer QH type=1）、ASYNCLISTADDR、USBCMD RUNSTOP|ASE、USBSTS HALT/ASS 等待。
- 控制传输：qTD（setup/data/status 三阶段，PID 0=OUT/1=IN/2=SETUP、TBYTES、CERR3、ACTIVE、DTOGGLE 31、IOC/错误位、buffer page 指针），QH 控制端点特性（C bit、MPLEN、EPS high=2、DTC=1、DEVADDR），轮询 qTD ACTIVE 清零/超时/错误位；完成 Get Device/Set Address/Get Config、解析 HID interface/endpoint（boot 协议 keyboard/mouse）、Set Configuration、HID Set Protocol/Idle。
- 中断 IN：KBD/MOUSE QH 各挂一个 qTD（EP1 IN、maxp 8/4、DTC toggle），`poll()` 检查 qTD 完成、读取报告并喂给 UHCI 共享 HID 解析/输入队列，翻转 data toggle 并重挂 QH/qTD；`uhci::poll/hid_present/take_mouse` 接入 EHCI。
- QEMU `usb-ehci` 端口复位后 PSPD 位未填但 PED=1（高速设备），按 CCS||PED 接受；`ich9-usb-ehci1`/Hub/全速 split 未做。

## 实测（PASS）
- QEMU 7.2.22 SeaBIOS TCG `-machine pc -m192 -nic none -vga std -display none`，`-device usb-ehci,id=ehci -device usb-kbd,bus=ehci.0 -device usb-mouse,bus=ehci.0`：
  - `serial-ehci-pc.log`：`[ehci] controller found`、`caplen=0x20`、`hcsparams=0x6`、`hccparams=0x6880`、`usbsts=0x8004`、`usbcmd=0x80021`；port1 键盘 `addr=1 proto=1 ep=1 maxp=8`、port2 鼠标 `addr=2 proto=2 ep=1 maxp=4`；`[ehci] ready kbd=1 mouse=1`、`[uhci] kbd=1 mouse=1`、`[kernel] desktop`。
  - `serial-ehci-ui.log` + `ehci-notepad.png`（1MB setup=1 配置盘 + QMP）：Esc 关闭开发者计划→Win+Q 输入 `note` Enter 打开记事本窗口（`[uhci] key report ...`）；3 次相对鼠标移动 `[uhci] mouse report dx=0c dy=06`，光标移动。
- Q35 回归（`serial-ehci-q35.log`）：q35 + usb-ehci + usb-kbd/mouse 同样枚举 `ready kbd=1 mouse=1`、desktop。
- 其他控制器回归（同一最终 ISO）：
  - SeaBIOS 无盘（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、desktop。
  - 纯 UHCI（`serial-uhci-regression.log`）：`HID keyboard/mouse ready`、`kbd=1 mouse=1`、desktop。
  - xHCI（`serial-xhci-regression.log`）：`ctrl wrap ok=70 fail=0`、`cmd wrap ok=70 fail=0`、`kbd=1 mouse=1`、desktop。
  - OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=91d7fa28...`、`wfs 3 PASS`、`wfa 3 PASS`、`uefi_verified=1`、desktop。
- 构建：kernel 633,576 B sha256 `91d7fa280567d78307432395c9ed9f42533e0f625c60add18b968f645f77b210`；ramdisk 131,072 B sha256 `584bb564...`；ISO 2,942,976 B sha256 `f79d54006aa71e327429c0c28d3df63cf0b6d0135ce5bc4e71e7385583eba2fb`。

## 边界
- 仅 QEMU `usb-ehci` 根端口高速 HID boot 协议键鼠（QEMU PC/Q35 实测）；不支持 companion UHCI 路由/Port Owner 切换、全速/低速设备 split 事务、Hub/复合设备/热插拔/等时/USB3/错误恢复、多配置、真实硬件/VMware。
- EHCI 使用异步调度链表承载控制与中断 IN 轮询（未启用 periodic frame list）；qTD 仅单页缓冲（≤4KB），无 ISO/SITD/FSTN；中断 IN 用轮询 qTD 完成位，不使用 EHCI 中断。
- 输入最终仍喂给共享 HID 解析/队列；无独立 EHCI 设备页绑定标记（未调用 pci::mark_bound）；新 ISO 仅在 build/out（发布同步见 evidence-release）。
