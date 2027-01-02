# 当前状态（2027-01-03，2.2 开发线）

**权威结论：目标未全部完成。** 逐项“已实测 / 未做”以 `docs/2.2-交付与边界.md` 为准；本文件给出权威数字与已完成清单。

## 权威数字

- main：`579cfbb` 之后最新提交（GitHub `WenFan-wfcc/wfOS`，已推送；本包为源码快照）。
- 最终 ISO：`dist/wfos-x64.iso`，2,936,832 B，sha256 `920916c83453dd35c25bb009c145f4d6b59e2062b872b3b9b36f3a297418df7d`。
- kernel.bin：628,064 B，sha256 `2a24139398f07ffe8cf64b83bec08216b1458efe1b3cd3a0752a170e0d73b7b8`；WFS 内存盘：131,072 B（128 块×1024B）。
- 内核装载 `0x100000`；页表 `0x2000000`；内存盘 `0x2100000`；页池 `0x5000000` 起；`.bigbss` `0xE00000`。
- 显示：SeaBIOS 2560×1600（QEMU -vga std 默认），OVMF 自动最大 32bpp；桌面双缓冲默认开启。
- 内置驱动 8 项 / 规划 2 项（WiFi、GPU）：`[drv] builtin=8 planned=2 owner_sig=1`。
- 商店目录 9 内置 / 1 WFA / 5 官网源：`[catalog] builtin=9 wfa=1 official=5 owner_sig=1`。
- 测试环境：QEMU 7.2.22 / SeaBIOS + OVMF / TCG。

## 已完成且已实测（截至 2027-01-03）

- **持久化/配置盘**：配置盘 v3（鼠标/首次设置/壁纸/任务栏名称/苹果模式/用户名/最多 5 条 WFA 登记）；WFA 包体槽提交式更新、损坏槽跳过、gen 选择、第 6 暂存槽（1MB 盘）；NVMe 配置盘；用户文本文件区 8×32KB + 主/备元数据（`note.txt`、记事本优先 WFS 恢复、shell `wls/wnew/wcat/wrm`）；HDA 音量/静音持久化（LBA4/5）；可选 shell 安装位图持久化（LBA6/7）；笔记旧 LBA1/2 双副本保留。
- **输入**：PS/2 键鼠；UHCI + HID boot 键鼠（直连与两级 Hub）；xHCI 根端口 HID 键鼠（控制/中断轮询、Link TRB 环回绕与周期翻转）。
- **存储/驱动/网络**：ATA/AHCI/IDE、NVMe、e1000/RTL8139、Intel HDA（启动三音提示、音量/静音设置与持久化，QEMU hda-output/48k/16bit/stereo）、ACPI 表发现、PCI 枚举/BAR/IRQ 绑定；内置 TLS 1.2 客户端（真实 Cloudflare GTS 证书链/通配符 SAN/NST/链回退）与 WFO `wfo://live` 在线文本拉取。
- **文件系统/桌面/应用**：WFS1 内存盘读写（create/remove/readback）；WFO 浏览器（自研排版/导航/状态页/live 页）；第一方计算器、记事本、文凡 Office、图片查看器、3D 演示、文凡安全；可选 CMD/PowerShell/bash/zsh 模块（设置内安装，安装状态持久化）。
- **信任链/启动**：WFA/驱动清单/商店目录/镜像清单 owner 签名；UEFI 启动验签 + `img_ver` 防回滚；BIOS 默认打印 `allow-unsigned-bios` 告警，`WFOS_REQUIRE_UEFI=1` 构建可明确拒绝 BIOS 路径；配置盘自动排除安装器候选。

## 未完成 / 边界（摘要）

- 国民级软件：微信/QQ/WPS/钉钉/抖音**不能运行**；仅实际加载过抖音官方下载器 PE32 并记录 162 个未实现导入/32 位兼容层失败点，未镜像/未分发官方安装包。
- 驱动：无 EHCI；xHCI 仅 QEMU 根端口 boot HID，无 Hub/复合设备/热插拔/等时/USB3；HDA 无录音/实际中断处理/通用 codec；WiFi/GPU 未接入；真实硬件/VMware 未验证。
- 安全：BIOS 路径无镜像验签（仅策略禁用/告警）；UEFI 引导器未走 Secure Boot；无 TPM/度量/吊销/密钥轮换；TLS 为 SOFT=1（不强制信任锚、无 P-384 验签/TLS1.3/OCSP/CT/HSTS）。
- 文件系统：WFS 用户文件仅 ASCII 文本 ≤32KB/最多8个、无子目录/权限/时间戳/加密签名；配置盘各裸扇区区段无全盘事务；WFA 第 6 暂存槽需配置盘≥1298扇区，小盘/6槽全满仍可能同槽覆盖；可选 shell 仅安装位图持久化（不持久化 Dock/壁纸下载/当前 shell）。
- 官网软件兼容层、完整 Win32 GUI/文件/注册表/COM/驱动框架等仍未完成。

## 证据索引

- 2027-01-03：`docs/evidence-hda-persist-20270103/`、`docs/evidence-shell-ui-20270103/`、`docs/evidence-opt-persist-20270103/`、`docs/evidence-bios-policy-20270103/`、`docs/evidence-wfa-extra-slot-20270103/`、`docs/evidence-xhci-wrap-20270103/`、`docs/evidence-wfs-user-20270103/`、`docs/evidence-wfo-live-20270103/`
- 2027-01-02：`docs/evidence-xhci-20270102/`、`docs/evidence-wfs-write-20270102/`、`docs/evidence-wfo-20270102/`、`docs/evidence-note-20270102/`、`docs/evidence-calc-20270102/`、`docs/evidence-hda-settings-20270102/`、`docs/evidence-pkg-20270102/`、`docs/evidence-rollback-20270102/`、`docs/evidence-official-load-20270102/`、`docs/evidence-cfg-20270102/`
- 早期综合/基线：`docs/evidence-hda/`、`docs/evidence-final/`、`docs/evidence-signing/`、`docs/evidence-uefi-boot/`、`docs/evidence-usb-hid/`、`docs/evidence-store/`、`docs/evidence-persist/`、`docs/evidence-wfa-persist/`、`docs/evidence-nvme/`、`docs/evidence-drivers/`
