# USB UHCI 主机控制器 + HID 键鼠驱动（2027-01-02）

最终 ISO（含 USB Hub 支持）：sha256 `0582aff42c4857de6c0aae9644cb4d38cdda2617c56236ef706e7c6f42a01ec7`（2,797,568 B，kernel.bin 574,272 B）；此前直连版为 `afeb8add…`。
环境：QEMU 11.1.0（`qemu-system-x86_64 --version`；早期轮次记录中的 7.2.22 系沿用旧记录，本轮按实测版本标注）/ SeaBIOS / TCG，`-m 512 -vga std`，2560×1600。

## 做了什么

- 新增 `kernel/src/uhci.rs`：
  - 通过 PCI 找 class `0c/03/00`（UHCI，QEMU 为 `8086:7020`），取 BAR4 I/O 基址，启用 I/O + Bus Master。
  - 控制器 HCRESET、中断关闭、4 KB 帧列表（1024 项）→ 3 个 QH（控制 / 键盘中断 / 鼠标中断）→ RS 启动；轮询调度，无中断。
  - 端口复位/使能（`PORTSC` PR/PE），对每个端口：地址 0 读 8 字节设备描述符取得 `bMaxPacketSize0` → `SET_ADDRESS` → 读完整设备描述符 → 读配置描述符（先 9 字节取 `wTotalLength`，再读全量）→ 解析 HID 接口（class 3 / subclass 1 / protocol 1 键盘、2 鼠标）与中断 IN 端点。
  - `SET_CONFIGURATION`、HID `SET_PROTOCOL(boot)`、`SET_IDLE(0)`；为中断 IN 端点建立 QH/TD 并轮询完成。
  - 控制传输：UHCI 每个 TD 只发一个 USB 包，数据段按 `maxp` 拆成多个 TD，DATA1/0 交替；无数据控制按 `bmRequestType` 决定状态阶段方向（修掉 SET_ADDRESS 状态阶段方向错误）。
  - 键盘：boot 报告 `[mod, rsvd, k0..k5]` → 与上一报告做差 → 生成 PS/2 set-1 扫描码（含 0xE0 扩展键）注入现有 `kb_byte()`；支持字母/数字/常用符号/Enter/Esc/Backspace/Tab/方向/Home/End/PgUp/PgDn/Delete/F1–F12/修饰键。
  - 鼠标：boot 报告 `[btn, dx, dy, wheel]` → 累计 dx/dy/wheel 与按键状态，由 `mouse_poll()` 经现有 macOS 加速曲线输出指针事件；滚轮 4 字节报告支持。
  - **USB Hub 支持**：设备描述符 `bDeviceClass=9` 时读 Hub descriptor（`GET_DESCRIPTOR 0x2900`，取 `bNbrPorts`/`bPwrOn2PwrGood`），逐端口 `SET_FEATURE(PORT_POWER)`、`GET_PORT_STATUS`、若 CCS 则 `SET_FEATURE(PORT_RESET)` 后读状态确认 ENABLE、清 C_CONNECTION/C_RESET，再递归 `enumerate_at(depth+1)` 枚举下游设备；支持根端口 hub 及其下游一级 hub（`depth>=2` 的 hub 跳过）。地址 1/2/3… 依次分配，HID 中断端点照常挂接。
  - 控制器初始化成功后调用 `pci::mark_bound(..., DRV_UHCI)`；设备页显示“USB UHCI + HID”。
- `desktop.rs`：`mouse_poll()` 先轮询 UHCI 报告并注入键码/鼠标事件；**检测到 USB 键鼠时忽略对应 PS/2 输入**，避免 QMP/真实环境中同一事件被 USB 与 PS/2 双路重复处理；无 USB HID 时完全走原 PS/2 路径。
- `pci.rs`：新增 `DRV_UHCI` 与 class `0c/03/00` 匹配“USB UHCI”，绑定后设备页显示“USB UHCI + HID”。
- `drivers/builtin.txt`：`input-usb-hid`（xHCI+HID，规划）改为 `usb-uhci-hid`（USB UHCI + HID 键鼠，内置）；清单变为 **内置 7 项 / 规划 3 项**（规划：Intel HDA、WiFi、GPU 加速）。
- `main.rs`：新增 `uhci::init()` 并输出 `[uhci] kbd=… mouse=…`。

## 实测

### 1) 枚举与驱动绑定（QEMU 11.1.0）

直连场景 QEMU 参数：`-device piix3-usb-uhci,id=uhci -device usb-kbd,id=kbd,port=1 -device usb-mouse,id=ms,port=2`；默认自动 hub 拓扑见 2b 节。

串口 `serial-uhci-input.log` 关键行：

```
[uhci] io base=0x000000000000c040
[uhci] usbsts=0x0000000000000000
[uhci] device port=1 addr=1 vid:pid=0000000000000627:0000000000000001
[uhci] hid ep=0000000000000001 maxp=0000000000000008
[uhci] HID keyboard ready
[uhci] device port=2 addr=2 vid:pid=0000000000000627:0000000000000001
[uhci] hid ep=0000000000000001 maxp=0000000000000004
[uhci] HID mouse ready
[uhci] kbd=1 mouse=1
[drv] builtin=7 planned=3 owner_sig=1
[drv] bound=3 pci=7
```

- `07-usb-device-page.png`：设置 → 设备与驱动显示“内置 7 项 · 规划中 3 项”“USB UHCI + HID 键鼠 内置”；PCI 列表中 `8086:7020 USB UHCI + HID` 绿点已绑定（`IRQ10 BAR4 IO c040`），`drv bound=3`（UHCI + PIIX IDE + e1000）。

### 2) USB 鼠标

- 指针移动：`01-before-move.png` → QMP `input-send-event rel (200,100)`、`rel (100,60)` → `02-after-move.png`，光标从约 (540,510) 移至约 (1110,790)；串口：
  `[uhci] mouse report btn=00 dx=7f dy=64 wheel=00`、`dx=49 dy=00`、`dx=64 dy=3c`。
- 按键/双击：`qemu_abs` 把指针放到“设置”图标后，QMP 定时双击（按下/抬起各 120 ms、两击间隔 140 ms）；串口 4 条 `[uhci] mouse report btn=01 dx=00 dy=00`；`06-usb-doubleclick-settings.png` 显示设置窗口打开。
- 说明：QMP `input-send-event` 同时投递给 PS/2 和 USB 鼠标；内核在 `mouse=1` 时忽略 PS/2 鼠标包，因此无重复/无叠加。

### 2b) USB Hub 拓扑（QEMU 默认自动 hub，不指定 port）

- QEMU 参数改为 `-device piix3-usb-uhci,id=uhci -device usb-kbd,id=kbd -device usb-mouse,id=ms`（不指定端口；QEMU 11 会自动把鼠标放到 port2 的 USB Hub 后面）。串口 `serial-uhci-hub.log`：

```
[uhci] device addr=1 vid:pid=...0627:...0001 class=0 depth=0
[uhci] HID keyboard ready
[uhci] device addr=2 vid:pid=...0409:...55aa class=9 depth=0
[uhci] hub ports=0x0000000000000008
[uhci] hub port device=0x0000000000000001
[uhci] device addr=3 vid:pid=...0627:...0001 class=0 depth=1
[uhci] HID mouse ready
[uhci] kbd=1 mouse=1
[drv] bound=3 pci=7
```

- `09-hub-before-move.png` → QMP 相对移动 → `10-hub-after-move.png`：hub 后面的鼠标驱动指针从约 (540,510) 移到 (1110,790)。
- `11-hub-keyboard-search.png`：Win+Q + 输入 `store` → 搜索命中应用商店。
- `12-hub-doubleclick-settings.png`：hub 后面的鼠标定时双击“设置” → 设置窗口打开（串口 `mouse report btn=01` 两次）。

### 3) USB 键盘

- `05-usb-keyboard-search.png`：QMP 发送 `meta_l + q`（Win+Q）→ 搜索面板打开；输入 `store` → 搜索框显示 `store`，最佳匹配“应用商店”。串口记录到 `mod=08`（左 Win）与 `s/t/o/r/e` 的 HID usage（0x16/0x17/0x12/0x15/0x08）；`meta_l` 单独按下还验证了开始菜单开关。
- 按键未走 PS/2：`kbd=1` 时 PS/2 键盘字节被忽略；若 USB 键盘不存在则 `kbd=0` 恢复 PS/2。

### 4) 回归

- **PS/2 无 USB 设备**：`-device piix3-usb-uhci` 不传键鼠（或普通启动）→ 串口 `[uhci] kbd=0 mouse=0`、`[drv] bound=2 pci=6`；QMP 双击仍能打开设置（`08-ps2-regression.png`），说明 PS/2 路径未破坏。日志 `serial-ps2-regression.log`。
- **UEFI 签名启动**（最终 hub 版）：`[uefi] image signature OK owner=1 kernel_sha256=e98b1e39…`、`[boot] uefi_verified=1`、`[drv] builtin=7 planned=3 owner_sig=1`。日志 `serial-uefi-signed.log`。
- **NVMe**：q35 + NVMe 1 MB 配置盘 → `[nvme] controller ready`、`[disk] kind=nvme`、`[cfg] v3 loaded setup=1 wp=3 …`、`[uhci] kbd=0 mouse=0`、`[drv] bound=2 pci=7`。日志 `serial-nvme-regression.log`。

## 边界 / 未完成

- **只支持 UHCI（USB 1.1）**；不支持 EHCI（USB 2.0）/xHCI（USB 3.x）。现代机器普遍只有 xHCI，因此该驱动主要覆盖老机器与 QEMU `piix3-usb-uhci`。
- **USB Hub 只支持到两级**（根端口 hub + 一级下游 hub；更深的 hub 在 `depth>=2` 时跳过）；只处理 hub 的端口电源/复位/状态与 C_CONNECTION/C_RESET，未处理 hub 中断端点、over-current、挂起/恢复、端口指示灯、复合设备（IAD）。
- 仅 HID **boot protocol**：不解析报告描述符，不支持 NKRO、多媒体/消费键、触摸板/数位板/绝对坐标；键位映射只覆盖常见键（无小键盘、无 AltGr/IME、无组合键全表）。
- 无热插拔/重连（只在启动时枚举一次）、无错误恢复状态机（出错仅记录并重新 arm，最多 3 条错误日志）；轮询调度、无中断；控制传输为同步等待；帧列表固定 1024 项、最多 2 个 HID 设备（键盘+鼠标各一）。
- 设备页“USB UHCI + HID”绑定以找到至少一个 HID 为准；未识别设备不会报详细描述符。
- 只在 QEMU 11.1.0 + SeaBIOS 下实测；未在真实 UHCI 硬件、UEFI+UHCI、热插拔、更深 hub 级联或低/全速混合场景验证。
- 输入注入仍复用既有 PS/2 扫描码/加速曲线；键盘映射表与桌面快捷键覆盖范围为既有逻辑，不含新增键。
