# xHCI 命令环/控制环回绕压测（70 笔 > 64 环容量）实测（2027-01-03）

## 改动（kernel/src/xhci.rs）
- 新增 `ring_pressure()`，在 xHCI 初始化枚举完设备后运行：
  - 控制环：对设备 0 连续执行 70 次 `GET_DESCRIPTOR(Device, 18B)` 控制传输；每次 3 个 TRB（Setup/Data/Status），超过控制环 64 项容量并多次回绕；统计 `[xhci] ctrl wrap ok=70 fail=0`。
  - 命令环：连续提交 70 个 No Op Command（TRB type 23），等待 Command Completion Event（cc=1），超过命令环 64 项容量并回绕；统计 `[xhci] cmd wrap ok=70 fail=0`。
- 复用此前补充的 `ring_push` Link TRB/周期翻转与事件环回绕；启动日志中可见 `[xhci] ring wrap` / `[xhci] evt wrap` 计数。

## 实测（PASS）
- 环境：QEMU 7.2.22 SeaBIOS TCG `-machine pc -m 192 -nic none -vga std -display none`，`-device qemu-xhci,id=xhci -device usb-kbd,bus=xhci.0 -device usb-mouse,bus=xhci.0`。
- `serial-ctrl-cmd-wrap.log`：
  - 枚举 slot1 键盘/slot2 鼠标后，`[xhci] ring wrap` 多次、`[xhci] evt wrap` 多次；
  - `[xhci] ctrl wrap ok=70 fail=0`；
  - `[xhci] cmd wrap ok=70 fail=0`；
  - `[xhci] init done`、`[uhci] kbd=1 mouse=1`、`[kernel] desktop`，无 `ctrl event cc`/`command completion error`/timeout 日志。
- UI 复测（`serial-ui-after-pressure.log`）：1MB setup=1 配置盘 + QMP 键盘：Esc 关闭开发者计划，Win+Q 输入 `cmd` Enter；串口持续收到 xHCI 键盘 `[uhci] key report` 并打开窗口 8，证明压测回绕后键盘仍正常。
- 回归（同一最终 ISO）：
  - SeaBIOS 无盘无网（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`。
  - 纯 UHCI（`serial-uhci-regression.log`）：`[uhci] HID keyboard ready`、`HID mouse ready`、`kbd=1 mouse=1`、desktop。
  - OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=6ee5aaf4...`、`[wfs] write 3 PASS`、`[wfa] 3 PASS`、`[boot] uefi_verified=1`、desktop。
- 构建：kernel 627,680 B sha256 `6ee5aaf4ded1d1b9339953b27d5d2bba5b46621bce72e124193afb62ed83a63e`；ramdisk 131,072 B sha256 `584bb564...`；ISO 2,936,832 B sha256 `d2f9726d5e32e1e00b0f2e45fb3b6a3eaa7f82a807e312b4b0792e83c538a384`。

## 边界
- 压测仅 QEMU `qemu-xhci` 根端口 boot HID 场景：控制环用 70 次 GET_DESCRIPTOR、命令环用 70 次 No Op Command；事件环回绕与传输环回绕由既有按键压测/本轮日志覆盖；未测试错误恢复/端点 halt/取消传输/多设备并发。
- xHCI 仍无 Hub/复合设备/热插拔/等时/USB3/SuperSpeed/真实硬件/VMware；No Op Command 支持依赖 QEMU xHCI 实现；新 ISO 仅在 build/out/（发布同步见 evidence-release）。
