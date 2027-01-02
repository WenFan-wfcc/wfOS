# 官方安装器实际加载实测：抖音官方下载器 PE32（2027-01-02 晚，失败点记录）

## 目标与合规
- 目标：按任务书优先项，**实际在 wfOS pehost 中加载一个官方安装器/主程序**并记录真实失败点，不再只做元数据登记。
- 样本：抖音官方下载页 `https://www.douyin.com/downloadpage` 给出的官方 PE32 下载器 `douyin-downloader-v3.2.0-win32-ia32-default.exe`（3,119,784 B，sha256 `a6f018539336570425955b25ebdca6f31462e1d5f5c354f627baa9e1d1c5a4a0`，Last-Modified 2023-12-13）。
- 仅临时下载到 `/tmp/douyin.exe` 做本次加载测试，测试后已删除，未入库/未镜像/未分发。

## 为加载所做的基础设施改动（已入库，不含官方 exe）
- **WFS 大文件**：`tools/mkwfs64.py` 对 >30 块的顺序连续文件写 inode type=2（`blocks[0]=首块, blocks[1]=块数`）；`kernel/src/wfs.rs` 读取 type=2 连续区，按卷头 `blocks*BS` 限制边界（上限 12MB）。
- **扩大内存盘/EFI 分区**：`build.sh` 支持 `WFOS_EXTRA_RAM=name=path` 与 `WFOS_RAM_BLOCKS=N`（默认仍 44 块 45KB）；`tools/mkfat.py` 动态 FAT12 大小/总扇区；`tools/mkimg64.py` 载荷超过 1.44MB 时跳过软盘镜像仅生成 CD ISO；`boot/uefi` ramdisk 装载 cap 0x40000→0x800000；`mm::PHYS_START` 0x2400000→0x5000000 给 0x2100000 起内存盘留出 47MB 空间。
- **pehost**：`BUF` 128KB→4MB（0x400000），`load_wfx` 用户镜像上限 4MB→8MB；PE32 导入表支持序号导入打印（COMCTL32 #17 不再被当作字符串指针导致装载阶段越界）。

## 实测结果（PASS=已实际加载并识别 PE；运行 FAIL）
- 测试 ISO：`WFOS_EXTRA_RAM='douyin.exe=/tmp/douyin.exe' WFOS_RAM_BLOCKS=3200` 构建，ramdisk 3,276,800 B / 10 文件，ISO 7,868,928 B（临时产物，未入库；测试后已恢复普通 45KB ramdisk 构建）。
- 在 WFO `wfo://compat` 页显示 `douyin.exe`（截图 `official-wfo-compat.png`），Enter 触发兼容层启动。
- 串口 `pehost-douyin.log` 关键结果：
  - `[pehost] 目标程序 douyin.exe`、`读取 3119784 字节`（WFS 大文件/4MB 缓冲读取成功）。
  - `machine=0x14c sections=5`、`PE32: image_base=0x400000 size=0x174000 entry=+0x338f`，0x1000/0x8000/0xa000/0x16b000 四节拷贝完成。
  - 解析 7 个 DLL、165 个导入：KERNEL32(65)、USER32(65)、GDI32(8)、SHELL32(6)、ADVAPI32(13)、COMCTL32(4，含序号#17)、ole32(4)。
  - 其中 162 个导入为“未实现”，仅 3 个落入 32 位桩（GetTickCount/ExitProcess/WriteFile）；`Sleep` 等虽在 64 位 shim 表但 32 位 `win32_id` 未映射，也报未实现。
  - 装载完成后进入 `切换到 32 位兼容模式运行 PE32 …`，随后内核用户态异常处理打印 `U`，pehost 恢复并打印 `[pehost] PE32 退出，返回码 0` / 退出；桌面回到 WFO compat 页（`official-after-launch.png`），**没有出现下载器窗口/界面/下载行为**。
- OVMF 冒烟（普通无官方 exe 构建）：`uefi-smoke.serial`：`[uefi] image signature OK owner=1 kernel_sha256=1c3cb154...`、`[wfa] 3 PASS / 0 FAIL`、`[boot] uefi_verified=1`、`[kernel] desktop`；pehost 演示 32/64 位仍通过。

## 真实失败点（仍不支持运行）
1. 32 位兼容层只有 5 个系统调用桩（WriteFile/ExitProcess/GetStdHandle/GetTickCount 等），缺 **USER32/GDI32 窗口与消息循环、SHELL32 文件对话框、ADVAPI32 注册表/令牌、COMCTL32 控件、OLE32/COM** 等 160+ 导入；未实现导入 IAT 填 0，入口执行到外部调用/回调即触发用户态异常（串口 `U`），程序无法呈现界面。
2. 无 Win32 GUI/窗口管理、无 W 系字符串/文件 API、无注册表/临时目录/进程创建/线程/文件读写完整实现；即使补齐导入，仍需安装器解包、COM、网络与大量 DLL 支持。
3. 32 位 thunk/栈/低端镜像区仍有限（image 地址 0x300000..0xF00000、thunk 64KB、单线程无 TEB/PEB/SEH）。
4. 未测试微信/QQ/WPS/钉钉安装器实际加载（体积 180–460MB；本轮验证了 WFS 大文件/4MB 缓冲路径，理论上可继续扩大块数/内存盘后用同一流程评估）。

## 边界
- 本轮实际加载并解析官方 PE 成功，但**运行失败**；微信/QQ/WPS/钉钉/抖音仍全部“不支持运行”，不得写成已适配。
- 测试用大 ramdisk/官方 exe 未保留在仓库/ISO/交接包中；普通构建仍为 44 块 45KB、EFI 2MB（动态逻辑保留）。
