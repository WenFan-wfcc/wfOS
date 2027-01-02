# 第一方计算器 + 桌面红屏/入口循环修复 证据（2027-01-02）

## 环境与构建
- Debian 12，QEMU 7.2.22（TCG，SeaBIOS；OVMF 冒烟另见下），`-m 160 -nic none -vga std -gdb tcp::1235 -qmp tcp:127.0.0.1:4470`。
- 构建命令：`cd /root/wfos-repo && WFOS_SIGNING_KEY=/root/owner-keys/wfos-release-key.json bash build.sh`
- 本次产物：`kernel.bin` 591,560 B（sha256 `c6d13a0c49cf65668921c8625951cf1510ed6f4f7b75110ca0c141c84fc2b2f7`）；`wfos-x64.iso` 2,813,952 B（sha256 `36ef19a0eb7f9718a5c28ce905d624d9540068e82d021ec484bc051932792386`）。

## 本轮改动
- `kernel/src/desktop.rs`：新增第 12 个内置应用「计算器」（索引 11）：桌面图标、开始菜单固定项、Win+Q 搜索（`calc calculator jisuanqi`）、窗口与任务栏/图标/苹果模式小图标；整数四则运算（`+ - * / =`、C 清空、`<` 退格、除零显示 Error），支持鼠标点击按钮与键盘输入（`0-9`、`+ - * /`、`=`/Enter、退格、C）。
- 修复验证中发现的通用循环遗漏（原硬编码 11/9/8）：
  - `draw()` 背景窗口循环 `< 11` 改为 `< st.open.len()`：此前计算器作为非前台窗口时不重绘/消失。
  - 开始菜单绘制与点击循环 `< 9` 改为 `< SP_KINDS.len()`：此前第 10 个固定项（文凡聊天/计算器排布）不可见/不可点。
  - 搜索面板绘制与点击循环 `< 8` 改为 `< list.len()`：此前超过 8 个匹配结果不显示/不可点。
  - Alt+Tab/窗口切换 `cycle_win()` 写死 9 改为 `st.open.len()`（12 个窗口全可循环）。

## 实测（SeaBIOS，PASS）
- 启动与自检：串口 `docs/evidence-calc-20270102/serial.log` 包含 `[wfa] 3 PASS / 0 FAIL`、`[drv] builtin=8 planned=2 owner_sig=1`、`[sec] 合计 12 PASS / 0 FAIL`、进入 `[kernel] desktop`。
- 首次开机向导：`calc-boot-modal.png`（开发者计划弹窗，Esc 关闭）、`calc-welcome.png`（用户名 wizard，输入 `wfos`）、`calc-welcome-eula.png`（EULA，Enter 同意）、`calc-desktop.png`（桌面图标含计算器）。
- 入口：
  - 桌面图标：`calc-desktop.png` / `calc-open.png` 可见「计算器」图标与窗口。
  - 开始菜单：`calc-start-menu.png`，点击固定项打开计算器（串口 `11` + `calc-open.png` 完整界面）。
  - 搜索：`calc-search.png` 输入 `calc` 显示「计算器」，Enter 打开 `calc-search-open.png`。
- 运算（串口 `[calc]` 日志逐键核对）：
  - 鼠标 `C, 1,2,+,3,0,=` → `42`：`calc-add-42.png`（`[calc] key=... disp=42`）。
  - 键盘 `C, 9,/,3,Enter` → `3`：`calc-keyboard-3.png`。
  - 鼠标 `C, 9,/,0,=` → `Error`：`calc-div0-error.png`。
  - 鼠标 `C, 7,x,8,=` → `56`：`calc-mul-56.png`。
  - 鼠标 `C, 9,-,5,=` → `4`：`calc-sub-5.png`。
  - 鼠标 `C, 9,<` → `0`：`calc-backspace-0.png`。
  - 清空后输入 `8`，拖动窗口到右侧，再从开始菜单打开「文凡 OS」(WFO)：`calc-bg-wfo.png` 显示计算器作为非前台窗口仍在后方重绘（琥珀色边框、显示 8），验证背景窗口循环修复。

## OVMF 冒烟（PASS）
- 命令：`qemu-system-x86_64 -machine q35 -m 192 -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.fd -drive if=pflash,format=raw,file=<OVMF_VARS_4M copy> -cdrom build/out/wfos-x64.iso -boot d -display none -vga std -serial file:... -monitor none -no-reboot -net none`
- 串口 `uefi-smoke.serial`：`[uefi] image signature OK owner=1 kernel_sha256=c6d13a0c...`、`[wfa] 3 PASS / 0 FAIL`、`[boot] uefi_verified=1`、`[drv] builtin=8 planned=2 owner_sig=1`、`[kernel] desktop`。

## 边界/未做
- 计算器仅整数四则运算，无小数/百分号/括号/历史/内存/科学函数；每次打开从 0 开始，不写入配置盘（无需持久化）；按钮布局固定 360×500 窗口。
- 桌面双击图标打开计算器沿用通用桌面双击逻辑；本轮自动化实测入口覆盖开始菜单与 Win+Q 搜索，未单独做桌面双击的自动化截图。
- 未新增记事本/截图/音乐播放器等其它第一方工具；商店目录未加入计算器条目（`[catalog]` 仍 9 内置/1 WFA/5 官网源）。
