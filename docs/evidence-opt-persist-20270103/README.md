# 可选功能安装状态持久化（配置盘 LBA6/7 双副本 + 重启恢复）实测（2027-01-03）

## 改动
- `kernel/src/persist.rs`：新增 `WFOPT001` 可选功能扇区（主 LBA6/备 LBA7，位于音频 LBA4/5 之后、LBA16 起 WFA 之前）：
  - 字段 magic8 + version=1 + mask(u32，仅 bit0..3 对应 CMD/PowerShell/bash/zsh) + FNV32 校验（前16字节）。
  - `opt_load()` 先读 LBA6 主副本，损坏/无效回退 LBA7；无配置盘/无效时默认 mask=0；日志 `[opt] loaded mask=N copy=1/2` / `[opt] defaults mask=0`。
  - `opt_save()` 读取 `sh::mask()`，先写备份 LBA7 再主 LBA6 并逐扇区回读校验；日志 `[opt] saved mask=N dual=1`。
- `kernel/src/sh.rs`：新增 `mask()` 与 `restore_mask(mask)`；恢复时置 `INS[i]` 并调用 `start(first)` 初始化已安装 shell 的首屏/提示符（不再是空白窗口）。
- `kernel/src/main.rs`：`persist::load()` 后调用 `persist::opt_load()` 和 `sh::restore_mask(...)`，桌面启动前恢复可选模块。
- `kernel/src/desktop.rs`：设置“应用”页点击 CMD/PowerShell/bash/zsh 下载安装后调用 `persist::opt_save()`。

## 实测（PASS）
- 环境：QEMU 7.2.22 SeaBIOS TCG `-machine pc -m 192 -nic none -vga std -display none`，1MB 配置盘（setup=1），QMP 键盘+PS/2 鼠标（Ctrl 涟漪坐标闭环）。
- 首启（`serial-save.log`）：`[opt] defaults mask=0`；Win+Q `set` 打开设置→“应用”页（`settings-before-install.png` 显示 CMD“下载”）；点击 CMD 行→`[opt] saved mask=1 dual=1`，按钮变“已安装”（`settings-installed.png`）。
- 同配置盘重启（`serial-restore.log`）：`[opt] loaded mask=1 copy=1`；设置“应用”页截图 `settings-restored.png` 仍显示 CMD“已安装”；不重新安装，直接 Win+Q 搜 `cmd` Enter 打开命令行，显示首屏提示与 `C:\wfOS>` 提示符（`shell-direct-after-reboot.png`），确认模块恢复可用。
- 清零主副本 LBA6 后重启（`serial-fallback.log`）：`[opt] loaded mask=1 copy=2`，从备份副本恢复。
- 回归（同一最终 ISO）：
  - SeaBIOS 无盘无网（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`。
  - OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=724b765f...`、`[wfs] write 3 PASS`、`[wfa] 3 PASS`、`[boot] uefi_verified=1`、desktop。
- 构建：kernel 625,536 B sha256 `724b765fa3b618d4d6591ea88eb599b97fc3ec53395ff83aa19306749c21b5cb`；ramdisk 131,072 B sha256 `584bb56439d2c87c9294040af3bc211470e51d7c16091ad1c7771fe8666d7879`；ISO 2,934,784 B sha256 `24d6aadddadeee0ae3978bd584874225568b56b691be578a4c8485832cf50ae3`。

## 边界
- 仅持久化可选 shell 模块安装位图（bit0..3），不持久化 Dock 实验性开关/壁纸下载状态/当前选中 shell 编号（重启后恢复为首个已安装 shell）；无卸载入口/卸载持久化。
- LBA6/7 为 FNV32 双副本裸扇区，无加密/签名；配置盘需 ≥8 扇区（1MB 盘满足）；两副本同时失败无事务保证；未验证四个 shell 同时安装的组合界面（共用同一位图路径）。
- 新 ISO 仅在 `build/out/`，未重发站点/Release。
