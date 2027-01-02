# macOS 风格鼠标逻辑与可调设置 · 实测证据

日期：2027-01-02。环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`，逻辑 1280×800（2560×1600 / scale=2）。

测试对象：本提交构建。最终 ISO sha256 `cf3454dae2b7ecf2465d30f1082e593de80587b1b7089883ef2cadfd9b82872c`（2,762,752 B）。
说明：设置页、速度、滚轮帧采集于加入 `reset_frac` 之前的同一源码构建（sha256 `9ec3a69103a40229a0459cd4697685e94c612e6579a7dae4d5b367b2cdfbec34`）；`reset_frac` 仅在绝对坐标注入/速度切换时清零相对加速余数，不改变这些界面/滚轮场景。PS/2 序列与 Ctrl 涟漪已在最终 ISO 上重新采集（`ps2final-*.png`、`ripple-ctrl.png`、`serial-final-run3.log`）。

## 1. 设置入口与默认值

设置 → **鼠标和其他设备**（`settings-mouse-default.png`）：

| 设置项 | 可选值 | 默认 |
| --- | --- | --- |
| 指针速度 | 0.5× / 0.75× / 1.0× / 1.25× / 1.5× / 1.75× / 2.0× | 1.0× |
| 按 Ctrl 显示定位涟漪 | 开 / 关 | 开 |
| 滚轮方向 | 自然滚动（macOS 默认）/ 传统滚动（Windows 习惯） | 自然滚动 |
| 每次滚动行数 | 1–10 行，1 行 = 24 逻辑像素 | 3 行 |

`settings-mouse-2x-traditional-5lines.png` 为调整后的设置页（2.0×、涟漪开、传统滚动、5 行）。设置立即生效；当前 WFS 只读，重启后恢复默认（页内已如实提示）。

## 2. 指针加速与速度

指针移动走 Apple 开源 IOHIDFamily 默认加速度表曲线（`IOHIDPointerScrollFilter.cpp` 的 `defaultAccelTable`，`IOHIDAcceleration.cpp` 的 `IOHIDPointerAccelerator`，`IOHIDAccelerationAlgorithm.cpp` 的 `IOHIDTableAcceleration`）；速度倍率作用在曲线增益上。绝对坐标邮箱不经过加速曲线；绝对注入会清零小数余数。

| 证据帧 | 环境/动作 | 结果 | 判定 |
| --- | --- | --- | --- |
| `speed-1.0-start.png` / `speed-1.0-after.png` | 1.0×；邮箱移到 (300,300)，QMP `rel dx=100` | (300,300) → (463,300)，+163 px；与曲线模型 +163 一致，误差 0 px | PASS |
| `speed-2.0-start.png` / `speed-2.0-after.png` | 2.0×；同上 | (300,300) → (627,300)，+327 px；与曲线模型 +327 一致，误差 0 px | PASS |

补充（前一构建、同源码）：1.25× 下 QMP `rel dx=100` 实测 (300,300) → (504,300)，+204 px，与模型 +204 一致。速度切换会立刻改变后续相对事件增益。

真实 PS/2 序列（最终 ISO：`ps2final-start.png` → `ps2final-1..4.png`，默认 1.0×，QMP `rel` 单轴 100/-100，避免超过 PS/2 单包 ±127 被 QEMU 拆分）：

`(640,400) → (803,400) → (803,563) → (640,563) → (640,400)`

与 `tools/input_matrix.py` 内的 Apple 曲线 Python 模型逐步一致（误差 0 px）。`serial-final-run3.log` 记录 `[mouse] intellimouse=1 id=3`、加速后的涟漪触发等。

## 3. 滚轮方向与行数

真 PS/2 滚轮已实现：`mouse_init` 通过采样率魔数序列（200/100/80）+ `0xF2` 设备 ID 协商启用 IntelliMouse 4 字节包；`mouse_poll` 解析第 4 字节 Z 轴（低 4 位符号扩展），并归一化 QEMU 线协议中“向上为负”为“向上为正”。滚轮由 QMP `input-send-event` 的 `btn` 事件 `wheel-up` / `wheel-down` 注入（`tools/wfos_auto.py wheel up|down`）；当前 QEMU 配置下 HMP `mouse_button 4/5` 与 VNC 滚轮未产出滚轮事件，不作为验收通道。

| 证据帧 | 设置 | 动作/现象 | 判定 |
| --- | --- | --- | --- |
| `wheel-natural-before.png` / `wheel-natural-after.png` | 自然滚动，3 行 | WFA 权限页；QMP `wheel-up`；前后帧 diff 42,204 px，内容上移（显示第 3–5 条） | PASS |
| `wheel-traditional-before.png` / `wheel-traditional-after.png` | 传统滚动，5 行 | 同页；QMP `wheel-down`；diff 38,760 px，滚到底部（第 4–5 条） | PASS |
| `wheel-wfo-before.png` / `wheel-wfo-after.png` | 传统滚动，5 行 | WFO 浏览器长页面；QMP `wheel-down`；diff 612,744 px，页面滚动且滚动条位置变化 | PASS |

串口日志含 `[wheel] z=1`（向上）/ `z=-1`（向下）；`serial-final-run1.log`、`serial-final-run2.log` 记录自然/传统与设置变更。WFA 许可证页、WFO 长页面均能滚动；聊天等尚无滚动状态的面板不在本轮范围。

## 4. Ctrl 定位涟漪

`ripple-ctrl.png`（最终 ISO）：指针位于 (420,360)，按 Ctrl 后 0.14s 抓帧，可见指针周围扩散的蓝色同心圆环。默认开启；在设置中关闭后按 Ctrl 不再触发：`settings-ripple-off.png` 为关闭后的设置页，`serial-final-run3.log` 末尾含 `[mouse] ripple=0`，之后发送 Ctrl 未再出现 `[ripple]` 日志。涟漪约 64 tick（0.64s）淡出，不拦截 Ctrl+Alt+W 等组合键。

## 5. 复现

```bash
# QEMU（需 -gdb 供绝对邮箱、-vnc 供抓帧、-qmp 供输入/截图）
qemu-system-x86_64 -m 512 -cdrom build/out/wfos-x64.iso -boot d -display none -vga std \
  -vnc 127.0.0.1:1 -gdb tcp::1235 -qmp tcp:127.0.0.1:4470,server=on,wait=off \
  -serial file:serial.log

# 观察鼠标初始化 / 滚轮
# [mouse] intellimouse=1 id=3； QMP wheel 会打印 [wheel] z=...
python tools/wfos_auto.py --port 4470 wheel up
python tools/wfos_auto.py --port 4470 wheel down

# 抓帧
python tools/vnc_input.py 127.0.0.1 5901 - shot frame.png

# PS/2 加速序列（默认 1.0×，单轴 ±100；脚本默认使用 /root 输出路径，Linux 云主机可直接跑）
python3 tools/input_matrix.py --env qemu-seabios ps2
```

## 6. 边界与未做

- 无配置盘时设置只在本会话生效；挂载带 `WFCFG001` 魔数（或全零≤2MB）的配置盘后，四项鼠标/滚轮/涟漪设置会保存并在重启恢复，见 [docs/evidence-persist/README.md](../evidence-persist/README.md)。WFS 本身仍是只读内存盘。
- 调试绝对邮箱绕过真实 PS/2 加速曲线；真实 PS/2 相对路径由 QMP `rel` 验证。鼠标加速曲线仅在 QEMU SeaBIOS 实测；OVMF/VMware 未在本轮复测鼠标设置（上一轮 OVMF 实测见 `docs/evidence-input/`）。
- 滚轮仅接入 WFA 权限页与 WFO 长页面；没有滚动状态的应用（聊天等）不会滚动。未做横向滚轮、惯性滚动。
- 鼠标加速曲线只实现 Apple 默认表（加速度索引 1.0）乘速度倍率，未实现系统设置里多档曲线插值/参数化曲线切换；Ctrl 涟漪为本次新增的可选可访问性效果，不是 macOS 原生功能。
