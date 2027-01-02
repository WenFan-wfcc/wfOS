# 可选命令行安装 + wls/wnew/wcat/wrm 界面实测 + 输入重绘修复（2027-01-03）

## 改动（kernel/src/desktop.rs）
- 修复可选命令行窗口键盘输入不触发重绘的问题：在 `ST.open[8] && ST.front==8` 分支，退格/回车/空格/普通字符输入后设置 `NEED = true`，使命令回显与输出立即显示，不再依赖鼠标移动触发重绘。
- 复测同时验证了设置 → 应用页 → 点击“Windows 命令行（CMD）下载”的安装路径：`sh::start(0)` 置已安装并打开命令行窗口 8。

## 实测（PASS）
- 环境：QEMU 7.2.22 SeaBIOS TCG `-machine pc -m 192 -nic none -vga std -display none`，1MB 配置盘（`WFCFG001` setup=1），QMP 键盘+相对鼠标（PS/2）自动化；用 Ctrl 涟漪串口坐标做闭环鼠标定位。
- 流程：
  1. Win+Q → `set` → Enter 打开设置（窗口 y=24 在 800 逻辑高度下贴底）；点击左栏“应用”页（截图 `settings-page4.png` 显示可选功能列表与“下载/已安装”）。
  2. 点击“Windows 命令行（CMD）”行 → 按钮变“已安装”，命令行窗口打开（`shell-opened.png`）。
  3. 在 shell 依次输入并回车：
     - `wls` → `持久用户文件: (空)`
     - `wnew demo.txt hello shell` → `已保存并持久化: demo.txt（重启后 wcat 可读）`
     - `wls` → `持久用户文件 (配置盘，重启保留):` / `demo.txt`
     - `wcat demo.txt` → `hello shell`
     - 截图 `shell-wls-wnew-wcat.png` 完整显示以上回显与输出。
  4. `wrm demo.txt` → `已删除持久用户文件: demo.txt`；`wls` → `(空)`；截图 `shell-wrm-wls.png`。
- 串口证据 `serial-shell-ui.log`：`[uf] loaded files=0 gen=0`；`wnew` 后 `[uf] meta gen=1 primary=1 backup=1`、`[uf] saved demo.txt len=11 slot=0`；`wrm` 后 `[uf] meta gen=2 primary=1 backup=1`、`[uf] deleted demo.txt`。
- 与既有持久化证据的关系：`wnew/wrm` 复用 `persist::uf_save/uf_delete` 与内存 WFS `create/remove`；重启恢复路径已由 `docs/evidence-wfs-user-20270103/` 的记事本 `note.txt` 清零旧 LBA1/2/主元数据损坏回退测试覆盖，本轮验证 shell 命令本身在已安装可选模块中可用并即时显示。

## 回归（PASS）
- SeaBIOS 无盘无网（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`。
- OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=d5247f07...`、`[wfs] write 3 PASS`、`[wfa] 3 PASS`、`[boot] uefi_verified=1`、desktop。
- 构建：kernel 623,312 B sha256 `d5247f0723b027f146ade8e77ce61be77e8298d4eeaa4ba736904947f744c529`；ramdisk 131,072 B sha256 `584bb56439d2c87c9294040af3bc211470e51d7c16091ad1c7771fe8666d7879`；ISO 2,932,736 B sha256 `d2aafdcf38b04f066e329c859d76fb6614f6dfd446724dc0edf7c0d8ee3d8ab0`。

## 边界
- 可选命令行模块仍为设置中手动安装的会话级功能（不跨重启登记）；本轮测试 CMD 界面，PowerShell/bash/zsh 共用同一 `uf_cmd` 与输入路径但未分别跑到界面。
- `wls/wnew/wcat/wrm` 仅管理配置盘用户区 ASCII 文本文件（≤32KB、最多 8 个），不提供通配符/管道/重定向/覆盖确认；`wcat` 仅显示前 480 字节；shell 输入行宽/缓冲仍有限。
- 鼠标自动化使用 PS/2 相对移动与 Ctrl 涟漪串口坐标闭环；非产品功能。新 ISO 仅在 `build/out/` 未重发站点/Release。
