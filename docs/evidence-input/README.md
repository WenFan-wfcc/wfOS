# 图形输入实测存档（进行中）

按用户要求，桌面图标网格化优先于四套环境的完整图形输入矩阵；本文件先归档此前已观察到的事实，未把“能进桌面/键盘能发”当作图形输入验收通过。

| 已观察项 | 环境 | 证据/结果 |
| --- | --- | --- |
| QMP `send-key` 注入 Enter | QEMU SeaBIOS | 上一轮在开发者计划弹窗触发上报、安装向导回车翻页均有效；仅证明键盘注入可用。 |
| HMP `sendkey ctrl-alt-w` | QEMU SeaBIOS | 能打开内置 WFA 安装向导；证明组合键注入可用。 |
| QMP 相对鼠标 `input-send-event rel` | QEMU SeaBIOS | 指针会移动，但相对事件叠加存在非线性/漂移，不能作为绝对定位验收；未用于通过判定。 |
| VNC 绝对 PointerEvent 到 PS/2 客户机 | QEMU SeaBIOS | 指针会移动但不落在目标像素，误差大；已在后续改为 gdbstub 绝对邮箱注入（见 `docs/evidence-desktop-grid`）。 |

**尚未完成**：QEMU SeaBIOS/OVMF、VMware BIOS/UEFI 四套的鼠标坐标误差≤2px、残影、快速移动、点击/拖拽/滚轮、键盘逐项前后帧矩阵。待图标网格任务后继续；不能将本文件视为输入通过报告。
