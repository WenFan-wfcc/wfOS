# WFS 用户文件持久化（配置盘用户区 + 双副本元数据 + 记事本重启恢复）实测（2027-01-03）

## 改动
- `kernel/src/persist.rs` 新增持久用户文件区（放在 1MB 配置盘 WFA 区之后的空闲区域）：
  - 布局：数据槽 8 个 × 32KB（LBA 656..1167），元数据双副本（主 LBA 1168 / 备 LBA 1169），与 LBA 0/3 配置、LBA 1/2 记事本旧扇区、LBA 16..655 WFA 槽不重叠；配置盘 < 1170 扇区时自动禁用并打印 `[uf] disabled`。
  - 文件目录 8 项（文件名 ASCII 1..24，禁止 `.wfx/.exe/.wfa`、不允许系统文件名、无子目录），内容上限 32KB；数据 FNV 校验，元数据 FNV 校验 + 代次 `gen`。
  - 写入流程：选择空闲槽（更新写入新槽，旧槽保留到提交后）→ 逐扇区写数据并回读比对 → 内存 WFS `create` 创建/覆盖 → 替换元数据双副本（先备份后主，均回读校验，任一副本成功即提交）→ 更新静态目录；删除仅允许目录内用户文件，写新代次元数据后移除 WFS 文件。
  - 启动 `uf_init()`：选择合法且代数更高的主/备元数据（主坏自动回退备），校验数据 FNV 后恢复进内存 WFS，遇到已有系统文件名跳过，打印 `[uf] loaded name len=N` / `[uf] loaded files=N gen=G`。
  - 新增 `uf_count/uf_name/uf_len`；`uf_save` 支持用户文件覆盖更新（系统文件名仍拒绝）。
- `kernel/src/desktop.rs` 记事本集成：
  - `Ctrl+S` 同时写旧配置盘 LBA1/2 双副本 + WFS 用户文件 `note.txt`（`[note] wfs_user=1`）；任一路径成功即显示“已保存”。
  - 启动恢复优先读取 WFS `note.txt`（`[note] loaded from wfs note.txt len=N`），缺失时回退旧 LBA1/2 双副本；页脚改为“WFS+配置盘持久化”。
- `kernel/src/main.rs`：WFS 挂载与 `write_selftest` 后调用 `persist::uf_init()`，再打印文件列表，因此串口可见 `file note.txt inode ...`。
- `kernel/src/sh.rs`（可选命令行模块，本轮未在界面中安装/执行）：新增 `wls / wnew / wcat / wrm` 用户文件命令并写入各 shell help；因 shell 是设置里需手动安装的可选功能，本轮持久化路径通过记事本实际验证。
- `kernel/src/wfo.rs`：现状页同步已完成项（WFS 用户文件持久化、记事本 WFS note.txt + LBA1/2）。

## 实测（PASS，QEMU 7.2.22 SeaBIOS TCG，1MB 配置盘，`-machine pc -m192 -nic none -vga std`，QMP 键盘自动化）
1. 首次启动：`[uf] loaded files=0 gen=0`、`[note] empty`；Win+Q 搜索 `note` 打开记事本，输入 `hello wfs` 换行 `persist`（17 B），Ctrl+S → 串口 `[note] saved len=17 dual=1`、`[uf] meta gen=1 primary=1 backup=1`、`[uf] saved note.txt len=17 slot=0`、`[note] wfs_user=1`、`[note] save ok`；截图 `uf-note-saved.png`。
2. 重启前**人为清零配置盘 LBA1/LBA2**（模拟旧记事本扇区损坏，仅保留新用户区）→ 重启：`[uf] loaded note.txt len=17`、`[uf] loaded files=1 gen=1`、WFS 列表出现 `file note.txt inode 11`、`[note] loaded from wfs note.txt len=17`；打开记事本显示完整 `hello wfs` / `persist`（`uf-note-restored.png`），证明内容来自新 WFS 用户文件持久化路径而非旧 LBA1/2。
3. 再输入 `2` 后 Ctrl+S 覆盖更新（18 B）：`[uf] meta gen=2 primary=1 backup=1`、`[uf] updated note.txt len=18 slot=1`；截图 `uf-note-updated.png`。
4. 清零主元数据 LBA1168 后重启：`[uf] primary metadata bad, using backup`、`[uf] loaded note.txt len=18`、`[uf] loaded files=1 gen=2`、`[note] loaded from wfs note.txt len=18`；截图 `uf-note-fallback.png`，双副本回退成功。
- 串口证据：`serial-boot1.log`、`serial-boot2.log`、`serial-boot3.log`、`serial-boot4.log`；截图 4 张；日志均含实际启动/保存/恢复记录。

## 回归（PASS）
- SeaBIOS 无配置盘无网启动（`serial-seabios-smoke.log`）：`[wfs] write 3 PASS / 0 FAIL`、`[tls] san PASS`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`（无配置盘时 `uf_init` 静默不启用）。
- OVMF（`uefi-smoke.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=48f4ecb2...`、`[wfs] write 3 PASS`、`[wfa] 3 PASS`、`[boot] uefi_verified=1`、`[kernel] desktop`。
- 构建产物：kernel 623,184 B；ISO 2,932,736 B sha256 `fba68fd8aa34dbfb8858e57015ba28a496ee24002fe6032aa537694d472ce391`；kernel sha256 `48f4ecb280c18d7552e1d18f899f6f514e0445cf315b56823fd7930f413db76d`；ramdisk 131,072 B sha256 `584bb56439d2c87c9294040af3bc211470e51d7c16091ad1c7771fe8666d7879`。

## 边界
- 仅 **文本用户文件**：文件名限 ASCII 1..24（字母数字 `. _ -`，不以 `.` 开头/结尾），拒绝系统文件名与 `.wfx/.exe/.wfa`；内容最大 32KB、最多 8 个文件，无子目录/重命名/权限/时间戳/加密/签名；FNV32 仅用于损坏检测，不是密码学完整性。
- 配置盘需 ≥1170 扇区（1MB）；旧版更小配置盘用户区禁用；新用户区不替代系统 WFS 文件，也不改变 WFS 内存盘 ramdisk 来源。
- 双副本元数据只保护用户区目录；数据槽在元数据提交前写入，崩溃可能留下孤立槽（后续会被复用）；更新时内存 WFS 已变更但元数据提交失败可能出现“本次运行新、重启回旧”；无并发保护/垃圾回收/日志压缩。
- 记事本仍是单文件 480 B ASCII，无多文件/中文/光标移动；`Ctrl+S` 同时写旧 LBA1/2 与 WFS `note.txt`，两者容量/校验策略不同；旧 LBA1/2 损坏时由 WFS 用户文件恢复。
- 可选命令行 `wls/wnew/wcat/wrm` 已编译但未在已安装 shell 的可选功能界面中实跑；该模块仍需在设置中安装。
- 新 ISO 仅在 `build/out/`，未重发站点/Release。
