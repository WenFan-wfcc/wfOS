# 项目是什么

文凡 OS（wfOS）是一个自研 x64 桌面操作系统教学/实验项目，目标是从 BIOS/UEFI 引导开始，完成自有内核、文件系统、图形桌面、应用包（WFA）与 Windows PE 兼容层，并在 QEMU 与 VMware 上可复现运行。

## 核心组成
- `src/boot/`：MBR/stage2（VBE、高位装载、unreal 模式拷贝）与 UEFI 装载器（GOP）。
- `src/kernel/`：Rust `no_std` 内核，含分页/页池、WFS、PS/2 键鼠、VBE/GOP 帧缓冲、桌面、终端、网络、TLS、WFA 包管理、聊天等模块。
- `src/user/`：ring3 示例与 PE 兼容宿主 pehost。
- `src/tools/`：镜像/文件系统/WFA 打包、字体生成、运行与自动化脚本。
- `src/server/os-worker/`：Cloudflare Worker 后台 `os.mcwfcc.win`（激活码、开发者、测试版权限）。

## 硬约束
- 内核与内存盘/页表必须使用高位布局：内核 `0x100000`、页表 `0x2000000`、WFS 内存盘 `0x2100000`、页池 `0x2400000` 起；低 1MB 只留引导。
- 只通过 `bash build.sh` 构建；禁止绕过构建脚本单独 cargo 拼产物（见 `docs/疑难杂症.md` 第 6 条）。
- WFA 安装包必须签名；未签名/摘要失败/验签失败一律拒绝安装。
- 云更新/权限校验必须真实请求后台，不可静默放行。
- 不得把 `账号.txt`、Cloudflare 令牌或任何真实口令写入仓库/证据/交接包。
