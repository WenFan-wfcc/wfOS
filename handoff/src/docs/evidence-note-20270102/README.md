# 第一方记事本 + 配置盘双副本持久化 证据（2027-01-02 晚）

## 环境与构建
- Debian 12，QEMU 7.2.22 / SeaBIOS TCG；配置盘 1 MB 全零 raw 盘（`-drive file=/tmp/note_cfg.img,format=raw,if=ide,index=0,media=disk`），`-m 160 -nic none -vga std -gdb tcp::1235 -qmp tcp:127.0.0.1:4470`。
- 构建：`WFOS_SIGNING_KEY=/root/owner-keys/wfos-release-key.json bash build.sh`；kernel.bin 595,848 B（sha256 `f8b43848ddaa85b7f3fc08f142c9c123c7f798f8e007c7fa8b46649a6d321671`），ISO 2,818,048 B（sha256 `4dc94d9de63da012bd122db1dc514001bb5749634ad65780ee6c4ef826bc58fe`）。

## 改动
- 新增第 13 个桌面内置应用「记事本」（app 索引 12）：桌面图标、开始菜单固定项、Win+Q 搜索（`note notepad text jishiben memo`）、窗口与任务栏/苹果模式小图标；键盘编辑：可打印 ASCII（字母/数字/标点，Shift）、空格、Enter 换行、Backspace、Tab→空格；`Ctrl+S` 保存；窗口底部显示字数/已保存或未保存/保存失败；内容超长自动换行并在窗口内滚动到尾部。
- 新增 `persist.rs` 记事本独立存储（配置盘 LBA1 主副本 + LBA2 备份副本）：扇区头 `WFNOTE01` + 长度 + FNV 校验 + 最多 480 B 文本；保存先写 LBA2 再写 LBA1 并逐扇区回读校验；读取优先 LBA1，损坏/缺失回退 LBA2。**不占用 LBA0 配置扇区与 LBA16 起 5×64KB WFA 包体槽**。
- 启动时 `note_init()` 从配置盘恢复；串口打印 `[note] empty` 或 `[note] loaded len=N copy=1/2`；保存打印 `[note] saved len=N dual=1` 与 `[note] save ok`。

## 实测（PASS）
1. 空白 1 MB 配置盘首启：Esc 关闭开发者计划→`2` 试用→欢迎页输入 `wfos`→EULA→桌面；串口 `[note] empty`。
2. 从开始菜单（第 10 个可见固定项，因文凡聊天未安装被跳过）打开记事本；`note-start-menu.png` 显示记事本图标。
3. 输入 `hello wfos` 回车 `123`：`note-typed-unsaved.png` 显示两行文本、字数 14、状态「未保存」。
4. `Ctrl+S`：串口 `[note] saved len=14 dual=1`、`[note] save ok`；`note-saved.png` 状态变绿色「已保存」。
5. 同一配置盘重启（Esc→`2` 直接进桌面，setup=1 跳过欢迎/EULA）：串口 `[note] loaded len=14 copy=1`；`note-reboot-loaded.png` 打开记事本显示 `hello wfos` / `123`，字数 14「已保存」。
6. 人为清零主副本 LBA1 后再重启：串口 `[note] loaded len=14 copy=2`；`note-fallback-loaded.png` 仍显示完整文本（备份副本回退成功）。
7. 日志：`serial-save.log`（首启保存）、`serial-reboot.log`（主副本恢复）、`serial-fallback.log`（备份回退）。

## OVMF 冒烟（PASS）
- `uefi-smoke.serial`：`[uefi] image signature OK owner=1 kernel_sha256=f8b43848...`、`[wfa] 3 PASS / 0 FAIL`、`[drv] builtin=8 planned=2 owner_sig=1`、`[boot] uefi_verified=1`、`[kernel] desktop`。

## 边界
- 记事本仅支持 ASCII 文本、仅尾部追加/退格，无光标移动/选区/复制粘贴/中文输入/打开多个文件/文件名管理；最大 480 B；无加密/签名（仅 FNV 校验），双副本只保护本记事本扇区，不等同于完整配置事务/全盘文件系统。
- 仍需从安装器页按 `2` 试用进入（配置盘被列为磁盘候选的既有边界未改）；新产物只在 `build/out/`，dist/下载站/Release 未在本轮重发。
