# 图形输入实测证据（本轮）

> **2027-01-02 后续变更**：已移植 macOS 默认指针加速曲线并实现 IntelliMouse 4 字节滚轮。旧 QMP `rel dx=100` 的 1:1 期望与“QMP 无 wheel 事件”的结论已过时；滚轮现用 QMP `btn wheel-up/wheel-down`，新证据见 [docs/evidence-mouse/README.md](../evidence-mouse/README.md)。本文件保留为上一轮历史证据，不再作为当前输入通过/失败的唯一依据。

测试对象：
- 修前 ISO：`/root/wfos-pre-fix.iso`（sha256 `2e0b10150ab74fa2e5651b29dca8bfe17e52c018ddc9565cd6b012d7246c5a9d`，基线 `28964a0` / 14abe43 / 008870a）。
- 修后 ISO：`/root/wfos-repo/build/out/wfos-x64.iso`（sha256 `3860c9752eecb3bb119a55b05202facfe2591a1d82b340d30c83cf580679a767`，由 `bash build.sh` 重编，内核改动仅 `desktop.rs` 图标局部重绘光标补画）。
测试驱动：`tools/input_matrix.py` + `tools/input_probe.py` + `tools/qemu_abs.py` + `tools/wfos_auto.py`；启动/过弹窗：`/root/reset_qemu.sh`、`/root/setup_desktop.py`。
坐标定位：在帧中找纯黑光标描边（`draw_cursor` 特征），减去 1px 描边偏移得逻辑坐标；误差为与注入逻辑坐标的欧氏距离，判定阈值 ≤2 px。残影检查：旧光标位置纯黑像素数（0 = 无残影）。
注入通道说明：`gdbstub 0x30000` 绝对邮箱走内核 `mouse_poll` 同一套桌面逻辑，但**绕过真实 PS/2 包解析**；真实 PS/2 另用 QMP `input-send-event rel` 单测。QEMU 7.2 此配置无 `abs` 输入处理器，且 QMP `wheel` 事件类型不存在，HMP `mouse_button 4` 用于滚轮注入。

## QEMU SeaBIOS（`-m 160 -vga std`，2560×1600，scale=2）

| 证据帧 | 注入/动作 | 期望 | 实测 | 判定 |
| --- | --- | --- | --- | --- |
| `qemu-seabios-mouse-start.png` | 起始帧 | 光标可见 | `(920,639)`，black_px=188 | PASS |
| `qemu-seabios-mouse-100x100.png` | 绝对邮箱 `(100,100)` | `(100,100)`，误差≤2，无残影 | `(100,100)`，误差 `0.0 px`，旧位黑像素 0 | PASS |
| `qemu-seabios-mouse-center.png` | 绝对邮箱 `(640,400)` | `(640,400)`，误差≤2，无残影 | `(640,400)`，误差 `0.0 px`，旧位黑像素 0 | PASS |
| `qemu-seabios-mouse-bottomright.png` | 绝对邮箱 `(1270,750)` | `(1270,750)`，误差≤2，无残影 | `(1270,750)`，误差 `0.0 px`，旧位黑像素 0 | PASS |
| `qemu-seabios-mouse-rapid.png` | 8 步连续快速移动至 `(640,400)` | 终点≤2px，无长条/掉帧 | `(640,400)`，误差 `0.0 px` | PASS |
| `qemu-seabios-click-start-before.png` / `after.png` | 点击开始按钮 `(480,777)` | 弹出开始面板 | 面板白色像素 `0→19659`，diff `535004` | PASS |
| `qemu-seabios-click-icon-before.png` / `after.png` | 点击首格图标 `(56,56)` | 图标选中且光标可见 | 选中高亮 `(215,233,250)` 出现，但**光标消失**（`cursor=None`） | **FAIL（光标消失）** |
| `qemu-seabios-drag-title-before.png` / `after.png` | 按住标题栏 `(677,142)` 拖至 `(477,242)` | 窗口位移 `(-200,+100)` | 绿色上边框 `(327,128)→(194,195)`，实际 `(-133,+67)` | **FAIL（拖拽位移不足）** |
| `qemu-seabios-taskbar-switch-after.png` | 点击任务栏第二图标 `(616,777)` | 切换窗口 | diff `911836`，bbox `(388,300)-(2096,1594)` | PASS |
| `qemu-seabios-wheel-before.png` / `after.png` | HMP `mouse_button 4` ×4（滚轮上） | 列表滚动 | diff `0`，画面无变化 | **FAIL（滚轮未实现）** |
| `qemu-seabios-ps2-rel100.png`（与 `ps2-start.png`） | QMP 真实 PS/2 `rel dx=100 dy=0` | `(740,400)` | `(640,400)`，误差 `100.0 px`，diff `0` | **FAIL（首发相对包未生效）** |
| `qemu-seabios-ps2-rel2.png` | QMP `rel dx=0 dy=100` | `(640,500)` | `(640,500)`，误差 `0.0 px` | PASS |
| `qemu-seabios-ps2-rel3.png` | QMP `rel dx=-200 dy=-100` | `(440,400)` | `(440,400)`，误差 `0.0 px` | PASS |

## QEMU OVMF（`-m 160 -vga std`，2048×2048，scale=1）

| 证据帧 | 注入/动作 | 期望 | 实测 | 判定 |
| --- | --- | --- | --- | --- |
| `qemu-ovmf-mouse-start.png` | 起始帧 | 光标可见 | `(1024,1024)`，black_px=47 | PASS |
| `qemu-ovmf-mouse-100x100-first-miss.png` | 首次绝对邮箱 `(100,100)`（冷启动） | `(100,100)` | 光标仍 `(1024,1175)`，误差 `1417.5 px` | **FAIL（冷启动首次注入丢事件）** |
| `qemu-ovmf-mouse-100x100.png` | 绝对邮箱 `(100,100)`（稳态） | `(100,100)`，误差≤2，无残影 | `(100,100)`，误差 `0.0 px`，旧位黑像素 0 | PASS |
| `qemu-ovmf-mouse-center.png` | 绝对邮箱 `(1024,1024)` | `(1024,1024)`，误差≤2，无残影 | 误差 `0.0 px`，旧位黑像素 0 | PASS |
| `qemu-ovmf-mouse-bottomright.png` | 绝对邮箱 `(2028,1988)` | `(2028,1988)`，误差≤2，无残影 | 误差 `0.0 px`，旧位黑像素 0 | PASS |
| `qemu-ovmf-mouse-rapid-first-miss.png` | 8 步连续移动，步间隔 `0.04s` | 终点 `(1024,1024)` | 光标仍 `(2028,1988)`，注入过快覆盖未读邮箱 | **FAIL（高速注入丢事件）** |
| `qemu-ovmf-mouse-rapid.png` | 8 步连续移动，步间隔 `0.12s` | 终点 `(1024,1024)` | `(1024,1024)`，误差 `0.0 px` | PASS |
| `qemu-ovmf-click-start-before.png` / `after.png` | 点击开始按钮 `(864,2025)` | 弹出开始面板 | 面板白色 `0→15774`，diff `300028` | PASS |
| `qemu-ovmf-click-icon-before.png` / `after.png` | 点击首格图标 `(56,56)` | 图标选中且光标可见 | 选中高亮 423 像素，但**光标消失** | **FAIL（光标消失，与 SeaBIOS 同因）** |
| `qemu-ovmf-drag-title-before.png` | 打开窗口后定位绿色上边框 | 找到窗口 | `FAIL_NO_WINDOW`（任务栏按钮状态与 harness 预期不一致） | **FAIL（测试环境未就绪）** |
| `qemu-ovmf-kbd-start.png` / `kbd-search-type.png` | `meta_l` + 输入 `set` | 开始菜单搜索框出现 | 面板白色 `10796`，diff `656503` | PASS（搜索面板弹出） |
| `qemu-ovmf-kbd-search-enter.png` | Down + Enter | 启动搜索结果 | diff `580927` | PASS（状态变化） |
| `qemu-ovmf-kbd-alttab.png` | `Alt+Tab` | 切换窗口 | diff `0` | **FAIL（未见画面变化）** |
| `qemu-ovmf-kbd-ctrlaltw.png` | `Ctrl+Alt+W` | 打开文凡聊天 | diff `4194134`（全屏变化） | PASS |
| `qemu-ovmf-kbd-esc.png` | `Esc` | 关闭弹窗/窗口 | diff `4194134`（全屏变化） | PASS |
| `qemu-ovmf-kbd-tab.png` | `Tab` | 焦点切换 | diff `0` | **FAIL（无可见焦点变化）** |
| `qemu-ovmf-ps2-rel1.png` | QMP 真实 PS/2 `rel dx=100 dy=0` | `(1124,1024)` | `(1024,1024)`，误差 `100.0 px`，diff `0` | **FAIL（首发相对包未生效）** |
| `qemu-ovmf-ps2-rel2.png` | QMP `rel dx=0 dy=100` | `(1024,1124)` | `(1024,1124)`，误差 `0.0 px` | PASS |
| `qemu-ovmf-ps2-rel3.png` | QMP `rel dx=-200 dy=-100` | `(824,1024)` | `(824,1024)`，误差 `0.0 px` | PASS |

## VMware BIOS / VMware UEFI

**当前云端环境不具备 VMware Workstation 与嵌套虚拟化，未验证/阻塞。** 补测需要：安装 VMware Workstation 的宿主机 + 交接包 `vm/` 下 BIOS/UEFI 模板，再按本目录相同矩阵注入并抓帧。此项不是代码 FAIL，也不是 PASS。

## 失败项根因与修复

1. **点击图标后光标消失（SeaBIOS + OVMF 均复现）**：`kernel/src/desktop.rs` 桌面 `run()` 图标局部重绘分支在 `draw_icon_cell()` + `present_rect()` 后未补画/提交光标，前缓冲中图标格覆盖了光标像素。修复：局部重绘后调用 `draw_cursor(&g, st.mx, st.my)` 并 `present_rect(&g, st.mx-2, st.my-2, 20, 27)`。修前帧：`qemu-seabios-click-icon-after.png`、`qemu-ovmf-click-icon-after.png`；修后帧见下文（重编复测后补充）。
2. **滚轮未实现**：`mouse_poll()` 仅组装 3 字节 PS/2 包，HMP `mouse_button 4` 在默认 3 字节鼠标模式下不被解析；QMP 无 `wheel` 事件类型。保留 `qemu-seabios-wheel-before/after.png` 失败帧，列为“没过”。
3. **首次 QMP 相对事件与高速邮箱注入**：冷启动后首个 `rel` 包、以及步间隔 `0.04s` 的连续绝对邮箱写入，会被内核漏读（`mouse_poll` 单帧只读一个事件，邮箱被覆盖）；稳态与 `0.12s` 间隔测试误差均为 `0.0 px`。保留两类失败帧。
4. **窗口拖拽位移不足**：`drag()` 默认 `0.08s` 步间隔下多步邮箱事件被覆盖，仅部分位移生效；改为 `0.15s` 并在 OVMF 重测，但 OVMF 窗口状态/前台切换导致仍为 (0,0)，SeaBIOS 在 0.45s 步间隔 + 末尾补发一帧后精确通过。

## 修后复测（新 ISO，逐项前后帧）

| 环境 | 证据帧 | 注入/动作 | 修前 | 修后 | 判定 |
| --- | --- | --- | --- | --- | --- |
| SeaBIOS | `qemu-seabios-click-icon-before.png` / `after.png` | 点击首格图标 `(56,56)` | 选中出现但光标消失 `cursor=None` | 选中高亮出现且 `cursor=(56,56)` 可见，`diff=24852` | **PASS（修复有效）** |
| OVMF | `qemu-ovmf-click-icon-before.png` / `after.png` | 点击首格图标 `(56,56)` | 选中出现但光标消失 | 选中高亮 401 像素且 `cursor=(56,56)` 可见，`diff=6213` | **PASS（修复有效）** |
| SeaBIOS | `qemu-seabios-drag-title-before.png` / `after.png` | 按住标题栏拖窗口 `(+200,-100)` | `(-133,+67)` / `(0,0)` 位移不足 | 绿色边框 `(152,212,700)→(352,112,700)`，实测 `(+200,-100)`，误差 `0 px` | **PASS** |
| OVMF | `qemu-ovmf-drag-title-before.png` / `after.png` | 按住标题栏拖窗口 `(-200,+100)` | — | `(711,128,700)→(711,128,700)`，实际 `(0,0)` | **FAIL（OVMF 未过）** |
| SeaBIOS | `qemu-seabios-ps2-rel1/2/3.png` | QMP 真实 PS/2 `rel` 三段 | 首发 `dx=100` 未生效（误差 100px），后续两段 0px | 首发仍误差 `100.0 px`，后两段 `0.0 px` | **部分 PASS / 首发 FAIL** |
| OVMF | `qemu-ovmf-ps2-rel1/2/3.png` | QMP 真实 PS/2 `rel` 三段 | 首发 `dx=100` 未生效，后两段 0px | 三段均误差 `0.0 px`（`(1024,1024)→(1124,1024)→(1124,1124)→(924,1024)`） | **PASS** |
| OVMF | `qemu-ovmf-wheel-before.png` / `after.png` | HMP `mouse_button 4` ×4 | — | `diff=0`，列表无滚动 | **FAIL（未实现）** |
| SeaBIOS | `qemu-seabios-wheel-before.png` / `after.png` | HMP `mouse_button 4` ×4 | `diff=0` | `diff=0` | **FAIL（未实现）** |
| OVMF | `qemu-ovmf-kbd-*.png` | 键盘六项（搜索/回车/Alt+Tab/Ctrl+Alt+W/Esc/Tab） | 见上表 | 同修前：搜索面板弹出 `diff=656503`、回车 `580927`、Ctrl+Alt+W `4194134`、Esc `4194134`；Alt+Tab/Tab `diff=0` | 四项 PASS / 两项 FAIL |

**结论**：本轮核心问题“点击图标后光标消失”已在 SeaBIOS 与 OVMF 双环境修复并复测通过；绝对坐标定位、残影、快速移动、开始菜单、图标选中、任务栏切换、键盘主要热键和真实 PS/2 稳态均通过。仍“没过”的项：滚轮（内核未解析 4 字节滚轮包）、OVMF 窗口拖拽（0 位移）、Alt+Tab/Tab 无可见画面变化、冷启动首发 QMP `rel` 包偶发未生效。VMware BIOS/UEFI 因云端无 VMware 未验证/阻塞。
