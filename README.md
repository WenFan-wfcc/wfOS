# wfOS x64

一个从引导扇区写到桌面的 64 位操作系统。自带文件系统、图形桌面和 Windows 程序兼容层。

![wfOS x64 桌面](https://aka.doubaocdn.com/s/JabFHtw7wh)

## 2.2 当前状态（重要）

- **最新构建（2027-01-03）**：`build/out/wfos-x64.iso`，2,942,976 B，sha256 `f79d54006aa71e327429c0c28d3df63cf0b6d0135ce5bc4e71e7385583eba2fb`；`kernel.bin` 633,576 B，sha256 `91d7fa280567d78307432395c9ed9f42533e0f625c60add18b968f645f77b210`；WFS 内存盘 131,072 B；对应 `main` 当前提交（见 `git log`/GitHub）。
- **已完成且实测**：配置盘 v3 + WFA 包体槽（第 6 暂存槽 / 提交式更新 / 损坏槽跳过与 gen 选择）+ NVMe 配置盘；UHCI（含两级 Hub）与 **xHCI** 根端口 HID 键鼠（含环队列 Link TRB 回绕）；Intel HDA 音频（实际 PCI IRQ 11 流完成中断、启动三音提示、音量/静音设置并持久化到 LBA4/5 双副本；hda-duplex ADC 采集流；ALSA Loopback 注入下采到非静音波形 peak=32715/nonzero=131004）；e1000/RTL8139 网络、内置 TLS 1.2 客户端与 `wfo://live` 在线拉取；WFS 内存盘可写（create/remove/readback）+ 配置盘用户文本文件持久化（`note.txt`、`wls/wnew/wcat/wrm`）+ 可选 shell 安装状态持久化；WFO 浏览器、计算器、记事本、文凡 Office、图片查看器、3D 演示、文凡安全等；owner 签名信任链（WFA/驱动/商店/镜像）与 UEFI 验签 + img_ver 防回滚；`WFOS_REQUIRE_UEFI=1` 可拒绝未验签 BIOS 路径。
- **未完成（不要当成已支持）**：微信/QQ/WPS/钉钉/抖音**仅记录官方下载器加载失败点，仍不能运行**；HDA 采集流已验证非静音波形（Loopback 注入）；无真实麦克风/录音 UI/导出回放/录音中断/通用 codec；EHCI 仅 QEMU 根端口高速 HID；USB Hub/xHCI 复合设备/热插拔/等时/USB3/全低速 split 未做；BIOS 路径无镜像验签/TPM/Secure Boot/吊销；xHCI 除命令/控制环回绕已压测外，Hub/复合设备/热插拔/等时/USB3/错误恢复仍未做；可选 shell 仅会话内安装状态持久化（Dock/壁纸下载状态未持久化）；真实硬件/VMware 未验证。
- **发布（2027-01-03）**：最新构建（含 HDA 实际 IRQ 11 中断）已同步到下载站 `http://64.176.222.138/`（ISO `wfos-2.2-20270103.iso`、交接包 `handoff-2.2-20270103.zip`）与 GitHub Release `v2.2.0` 预发布资产；下载站首页与 `docs/2.2-交付与边界.md` 已同步最新功能/边界。
- 逐项清单与证据索引：[docs/2.2-交付与边界.md](docs/2.2-交付与边界.md)。交接包在仓库 `handoff/` 与 Releases。

## 支持 wfOS（爱发电 / B 站）

- 爱发电主入口（新账号 `wfccpan`）：<https://ifdian.net/a/wfccpan> · 档位：<https://ifdian.net/a/wfccpan/plan>
- 备用/旧主页（`WenFan_wfcc`）：<https://afdian.com/a/WenFan_wfcc>
- B 站主页：<https://space.bilibili.com/3546867283528001>
- 赞助页：<https://pay.mcwfcc.win/>（赞助档位跳转爱发电；网盘扩容/定制服务可先在下单页登记订单号，再到爱发电支持并备注订单号，站长确认后发兑换码/交付）
- 说明：新账号尚未完成实名认证/收款方式，需站长本人完善；收入以实际确认订单/爱发电记录为准，不虚报。旧 `WenFan_wfcc` 仅备用。

## 能做什么

- **插盘即开**：镜像写入光盘或 U 盘，开机自启，几十秒进桌面；不安装、不分区、不改动原有系统
- **自己的文件系统**：自研 WFS1，从超级块到目录项全部自己定义；内存盘支持 create/remove/readback，配置盘上提供用户文本文件持久化与新用户文件区（系统文件受保护）
- **能跑 Windows 程序**：自带兼容层，真实的 Win32 与 Win64 可执行文件可直接加载运行，导入表、重定位、系统调用逐项实现
- **完整桌面**：浅色圆角窗口、三色灯、图标可拖动、窗口可拖动、任务栏带图标并可拖动排序；窗口展开与开始面板滑出渐入动画；窗口绿框＝正在最前台，黄框＝正在使用但不在最前；图标拖到任务栏即生成快捷方式
- **首次启动**：欢迎页写明全部操作方式，可一键跳过；随后是 EULA 协议页，点蓝字同意即进入桌面
- **文凡 Office**：直接解析 DOCX（ZIP + XML）与 TXT，正文按段落与换行排版
- **图片查看器**：内置 PNG 解码（DEFLATE 解压 + 逐行反滤波），按窗口自适应缩放
- **字体引擎**：内置 TTF（cmap/glyf 简单与复合字形）与 OTF/CFF（Type2 指令、局部/全局子程序、flex、CID FDSelect）解析，另支持 TTC 字体集合；标题按矢量字体渲染
- **3D**：自带 3D 渲染器，透视投影 + Z 缓冲 + 定向光，SSE2 批量顶点变换与双缓冲上屏，桌面内独立窗口渲染，双缓冲上屏，画面稳定不闪烁
- **应用商店**：内置应用商店，扫描自研文件系统里的应用并列出，可直接运行
- **自适应分辨率**：720p 到 4K 主流分辨率全部支持，界面按屏宽自动缩放
- **中文原生**：四千余汉字字形内嵌在内核里，界面与控制台全中文
- **极小**：内核约 625 KB，整盘镜像约 2.93 MB
- **干净**：不安装、不分区；无配置盘时完全跑在内存；有 1MB 配置盘时可保存设置/记事本/用户文本/WFA/可选模块；网络仅在云更新检查或 WFO 主动拉取时使用
- **用户态隔离**：应用跑在最低权限环，出错只影响自己

## 界面

| 用户协议（首版） | 开始菜单 | 文凡 Office |
| --- | --- | --- |
| ![](https://aka.doubaocdn.com/s/ynLs8l5inH) | ![](https://aka.doubaocdn.com/s/JabFHtw7wh) | ![](https://aka.doubaocdn.com/s/PJAkYzmy7Z) |

3D 演示：透视立方体，Z 缓冲 + 定向光 + SSE2 顶点变换：

![](https://aka.doubaocdn.com/s/J2XX2moaOw)

云更新（云控）窗口，打开即自动拉取清单：

![](https://aka.doubaocdn.com/s/lrjjQbUAaQ)

绿色边框＝最前台正在使用，黄色边框＝正在使用但不在最前：

![](https://aka.doubaocdn.com/s/UXjzKYhKiQ)

## 下载

| 文件 | 说明 |
| --- | --- |
| [Releases](https://github.com/WenFan-wfcc/wfOS/releases) | 启动镜像、完整源码、校验清单 |

## 运行

**方式一：直接构建（推荐）**

```bash
bash build.sh                      # 产出 build/out/wfos-x64.iso
python3 tools/run64.py build/out/wfos-x64.iso shot.png 10   # 无头跑一遍并截图
```

**方式二：用现成镜像**

把 `wfos-x64.iso` 写入光盘/U 盘，或直接在虚拟机（VMware / VirtualBox / QEMU）里挂载启动。

BIOS 与传统引导、UEFI 原生引导双支持。VMware 客户机类型选「其他 64 位(2)」，具体参数见《疑难杂症》第 15 条。

## 目录

```
boot/    引导（MBR + stage2，直接进长模式）
kernel/  内核（长模式、分页、WFS、控制台、桌面、系统调用、PE 兼容层）
user/    用户态：libsys 系统调用库、hello 示例、pehost 兼容层宿主
tools/   镜像/文件系统/PE/WFX 打包与测试脚本
demo/    PE 演示程序源码
targets/ 编译目标描述
build.sh 一键构建
docs/    开发指南与疑难杂症
```

## 构建

需要 rustc nightly、nasm、python3、qemu（可选）。首次构建若缺 `kernel/src/font.rs`，会自动调 `tools/genfont64.py` 从系统字体生成字形表（约 640 KB，需文泉驿与 DejaVu 字体），随后与 `kernel/src/font_tail.rs` 拼成完整字库模块。

```bash
bash build.sh
```

## 许可与协议

- 许可协议：[WFSAL-2.0](LICENSE)：源码仅公开供阅读，**禁止任何未授权的商业使用与修改**（含非商业再分发与修改），完整官方发行版可个人非商业安装运行
- 用户协议：[EULA v1](EULA.md)：当前为非正式版，可能存在隐性缺陷，正式版发布后修订
- 协议全文历史：[wfOS-EULA](https://github.com/WenFan-wfcc/wfOS-EULA)

著作权 WenFan_wfcc (c) 2026

---

本系统采用 Rust 语言全量编写，原生支持。

## 云端更新（云控）

桌面新增「云更新」应用，打开即自动向云端拉取清单并比对版本；清单为纯文本，内核侧只用 HTTP（无 TLS），因此需要一个 80 端口可直连的地址。

清单格式（`update.txt`）：

```
ver=1.2.0
notes=更新条目一|更新条目二|更新条目三
banner=云端推送的一句话
3d=1
```

- `ver` 与内置版本不同即显示「发现新版本」
- `notes` 用 `|` 分隔，逐条显示在窗口内
- `banner` 显示在按钮上方，可用于下发公告
- `3d=0` 可远程隐藏 3D 演示入口（远端开关）

默认地址：`http://xiazai.mcwfcc.win/wfos/update.txt`，可在内存盘放入 `cloud.cfg`（`host=` / `port=` / `path=`）覆盖。

## 网卡适配

- Intel e1000（QEMU / VMware / VirtualBox 常见）
- Realtek RTL8139 及同族 8136 / 8167 / 8168 / 8169 / 8111 / 8100（PIO）

两者均已在 QEMU 下实测 DHCP 获取地址成功，并完成 DNS → TCP → HTTP 的完整链路验证。

## 3D

内置 `g3d` 渲染器：透视投影立方体、16 位 Z 缓冲、逐面定向光、SSE2 四顶点批量变换与双缓冲，桌面「3D 演示」窗口为静态定帧渲染（避免与窗口重绘交错）。

## 安装应用

- WFA PKG1 正式规范见 [docs/wfa-spec.md](docs/wfa-spec.md)。
- 打包并签名：`python3 tools/mkwwfa.py build packages/文凡聊天 -o build/out/文凡聊天-1.0.0.wfa --sign --verify`。
- 系统安装器强制校验魔数、长度边界、必填字段、版本、kind、权限、整体 SHA-256 与 RSA-2048 签名；未签名、摘要错误、签名失败都会拒绝并显示中文原因。
- 五页向导：欢迎 → 权限与许可 → 安装位置 → 进度（可取消回滚）→ 完成；同 ID 已安装先给“升级 / 修复 / 卸载”，卸载后同步移除桌面图标与开始菜单项。
- 文凡聊天 `wfc.chat` 为签名 `app` 包，含 96×96 图标、主题与 6 条快捷短语；安装后可在“我 → 主题”切换晨曦配色，短语可插入会话输入框。
- 自动化/调试快捷键：桌面 `Ctrl+Alt+W` 打开内置聊天 WFA 进入安装向导；向导内 Enter 下一页、`U/R/D` 选择升级/修复/卸载、`Y` 确认卸载、完成页 `O` 立即打开。QMP 截图/键盘封装见 [docs/自动化测试通道.md](docs/自动化测试通道.md)。
- 桌面图标采用 Win11 风格 96×96 网格（48 图标 + 8 上距 + 两行 16 字体 + 8 下距），首格 (8,8)，列优先排布；拖动实时 `grid_snap()` 吸附，只重画旧格+新格。`Ctrl+Alt+G` 可切换调试网格线。证据见 [docs/evidence-desktop-grid/README.md](docs/evidence-desktop-grid/README.md)。
- 鼠标逻辑：指针加速移植 Apple 开源 IOHIDFamily 默认加速度表（低速精细、快速加速）；设置 →「鼠标和其他设备」可调指针速度 0.5×–2.0×、滚轮方向（自然/传统）、每次滚动 1–10 行、按 Ctrl 显示定位涟漪（默认开）。IntelliMouse 4 字节滚轮已接入 WFA/WFO；四项设置可写入配置盘、重启保留（无配置盘时仅会话内生效）。证据与用法见 [docs/evidence-mouse/README.md](docs/evidence-mouse/README.md)、[docs/evidence-persist/README.md](docs/evidence-persist/README.md)、[docs/自动化测试通道.md](docs/自动化测试通道.md)。
- 默认应用图标：内置 11 个应用统一重绘为 macOS 风格彩色渐变圆角底板（56×56、圆角 15）+ 居中白色符号；桌面、开始菜单、搜索、Dock、任务栏共用同一套图形（`glyph_apple()` / `mini_apple()`）。开始菜单未安装的聊天不再留下空位。证据见 [docs/evidence-icons/README.md](docs/evidence-icons/README.md)。
- 故障屏（蓝屏）：内核 panic 与内核态 CPU 异常统一进入简洁蓝屏——深蓝底、`: (`、标题、停止代码（`KERNEL_PANIC` / `CPU_EXCEPTION`）、文件:行或简短原因、重启提示，并同步串口；不堆寄存器/长错误码。实现 `kernel/src/bsod.rs`，证据见 [docs/evidence-bsod/README.md](docs/evidence-bsod/README.md)。
- WFA 签名信任根：内核只信 `kernel/src/wfa_key.rs` 中的主人发布公钥（RSA-2048）；私钥在仓库外 `owner-keys/`，不回退开发密钥。`build.sh`/`mkwwfa.py` 自动优先 owner 密钥，安装向导显示“主人发布签名有效”。旧开发密钥签的包会被拒绝。说明见 [docs/签名与信任根.md](docs/签名与信任根.md)，实测见 [docs/evidence-signing/README.md](docs/evidence-signing/README.md)。
- 持久化地基：`kernel/src/persist.rs` 配置盘扇区（v2，兼容 v1）保存鼠标速度/滚轮方向/行数/Ctrl 涟漪，以及首次设置完成、壁纸、任务栏应用名称、苹果模式、用户名；启动恢复，`setup=1` 时跳过欢迎/EULA。只对带 `WFCFG001` 魔数或全零小盘（≤2MB）启用。实测 `[cfg] v2 loaded setup=1 wp=2 names=1 mac=1 user=wfos` 与设置改动保存。证据见 [docs/evidence-persist/README.md](docs/evidence-persist/README.md)。
- 内置驱动注册/签名清单与 PCI 枚举：`drivers/builtin.txt` 列出真实内置的 8 项与规划中 2 项（NVMe、USB UHCI、HDA 接入后为 8/2），owner 签名启动验签（`[drv] ... owner_sig=1`）；`pci.rs` 枚举 PCI 设备并按 vendor/device/class 匹配现有驱动（e1000/RTL8139/AHCI/IDE/NVMe/UHCI/HDA/帧缓冲），设置 →「设备与驱动」显示清单与设备表（`[pci] devices=N`）。证据见 [docs/evidence-drivers/README.md](docs/evidence-drivers/README.md)。
- 驱动框架 v0：`acpi.rs` 扫描 RSDP 并解析 RSDT/XSDT，统计 FADT/MADT/HPET/MCFG 与 MADT 的 LAPIC/IOAPIC/ISO（`[acpi] tables=4 xsdt=0 lapic=1 ioapic=1 iso=5 hpet=1 mcfg=0`）；`pci.rs` 读取 BAR0–BAR5、IRQ line、command/status；真实初始化成功的 e1000/RTL8139、AHCI、PIIX IDE、NVMe、UHCI、HDA 分别打绑定标记，串口 `[drv] bound=2 pci=6`（IDE+e1000）、`bound=2 pci=7`（AHCI+e1000 或 NVMe+e1000）、`bound=3 pci=7`（UHCI+IDE+e1000）、`bound=4 pci=8`（HDA+UHCI+IDE+e1000）；设备页显示 `●` 已绑定 / `○` 仅识别、`BARn`/`IO` 与 `IRQ`。证据见 [docs/evidence-drivers/README.md](docs/evidence-drivers/README.md)。仍不是完整驱动框架：无 AML 解释器/ACPI 命名空间、IRP 式异步 I/O、PnP/电源、IOMMU/DMA 仲裁、用户态驱动宿主；WiFi/GPU 仍为规划。
- NVMe 驱动：新增 `kernel/src/nvme.rs`（Admin 队列 + I/O 队列 + Identify + 单扇区读写，512B LBA、轮询、关中断），`ata::probe` 顺序 NVMe→AHCI→IDE；实测 q35 + 1 MB NVMe 盘：`[nvme] controller ready`、`[disk] kind=nvme`、`[cfg] v3 loaded`，保存后直接读镜像 LBA0 得 `WFCFG001`，重启恢复 `wp=3` 并再次保存；设备页显示内置 6 / 规划 4、`1b36:0010 NVMe 存储` 已绑定（IRQ11 BAR0 febf0000）。IDE/AHCI/UEFI 签名启动回归通过。证据见 [docs/evidence-nvme/README.md](docs/evidence-nvme/README.md)。边界：仅 512B LBA、单控制器/单命名空间、队列 ≤64、单页 PRP、无中断/电源管理，未测 4K LBA/大容量/从 NVMe 启动。
- USB UHCI + HID 键鼠：新增 `kernel/src/uhci.rs`（UHCI 控制器复位/帧列表/QH/TD、控制传输按 maxp 分片、SET_ADDRESS/配置描述符、HID boot 协议中断 IN 轮询、**USB Hub 端口电源/复位与下游设备枚举（最多两级）**；键盘报告映射为 PS/2 扫描码注入 `kb_byte`，鼠标报告经现有加速曲线注入 `mouse_poll`；检测到 USB HID 时忽略对应 PS/2 输入避免重复）。实测 QEMU 11.1.0 `piix3-usb-uhci`：直连与默认自动 hub 拓扑（键盘 addr1、hub addr2、鼠标在 hub port1 → addr3）均 `[uhci] kbd=1 mouse=1`、`[drv] builtin=7 planned=3 owner_sig=1`、`bound=3 pci=7`；USB 鼠标移动/双击打开设置、USB 键盘 Win+Q 搜索并输入 `store` 命中应用商店；hub 后的鼠标/键盘同样通过；设备页显示“内置 7 / 规划 3、USB UHCI + HID 已绑定”；PS/2 无 USB 回归、UEFI 签名启动、NVMe 回归通过。证据见 [docs/evidence-usb-hid/README.md](docs/evidence-usb-hid/README.md)。边界：仅 UHCI（不支持 EHCI/xHCI）、Hub 最多两级且未处理 hub 中断/over-current/复合设备、仅 HID boot 协议、键位映射有限、无热插拔/中断；规划剩 HDA/WiFi/GPU。
- Intel HDA 音频：新增 `kernel/src/hda.rs`（控制器复位、CORB/RIRB 轮询 verb、QEMU `hda-output` codec NID2 DAC→NID3 line-out、48kHz/16-bit/立体声、29 项 BDL DMA）；启动播放 0.6s 三音提示音（660/880/1320Hz）。实测 QEMU 11.1.0 `intel-hda + hda-output` + WAV 后端：`[hda] codec 1af4:0012`、`[hda] chime started`、`[hda] ready=1`、`[drv] builtin=8 planned=2 owner_sig=1`、`bound=4 pci=8`；设备页显示内置 8 / 规划 2、`8086:2668 Intel HDA 音频` 已绑定；`docs/evidence-hda/hda-chime.wav` 峰值 11980、RMS≈6383、非零采样 66136/66152，分段频率 660/880/1320Hz 与设计一致；无 HDA 时 `[hda] ready=0` 不影响启动；UEFI 签名启动通过。证据见 [docs/evidence-hda/README.md](docs/evidence-hda/README.md)。边界：仅 QEMU hda-output codec 拓扑、固定格式、仅启动提示音（无通用播放/录音/音量接口/中断/真实硬件验证）。
- 镜像签名与 UEFI 启动验签：`tools/sign_image_manifest.py` 用 owner 私钥签 `kernel.bin`+`ramdisk.wfs` 的 SHA-256/大小清单 `image.sig`；UEFI 引导器复用 `kernel/src/rsa.rs` 与同一 owner 公钥，在跳转内核前验签并比对哈希，拒绝时 `[uefi] boot refused` 并停住；通过则写 `BOOTINFO+48`，内核日志 `[boot] uefi_verified=1`。实测 owner 签名通过、内核/内存盘被改与 dev 密钥重签三组均被拒绝；UEFI 下还通过 ACPI 配置表补齐 RSDP（OVMF `tables=6`、含 MCFG）。**边界**：UEFI 引导器自身未签名、非 Secure Boot、无 TPM/回滚保护；BIOS 路径不验签（`[boot] uefi_verified=0`）。证据见 [docs/evidence-uefi-boot/README.md](docs/evidence-uefi-boot/README.md)。
- 应用商店 2.0 目录：`store/catalog.txt` 三层——内置应用 9 个、已支持 WFA（文凡聊天）、国民级软件 5 个（微信/QQ/WPS/钉钉/抖音，均标注“官网获取（适配中）”与官方域名）；owner 签名后启动验签（`[catalog] builtin=9 wfa=1 official=5 owner_sig=1`），商店离线显示签名目录。官网安装包尚未适配运行，仅目录登记。证据见 [docs/evidence-store/README.md](docs/evidence-store/README.md)。
- 商店 WFA 入口与登记持久化：商店“文凡聊天”可点击打开 WFA 安装/升级/修复/卸载向导，已安装时显示“已安装”；配置盘 v3 追加最多 5 条 WFA 安装登记，安装/卸载后自动保存，启动恢复并同步桌面图标。实测 `[cfg] v3 loaded ... wfa=1` 与卸载后 `[cfg] saved ... wfa=0`。证据见 [docs/evidence-store/README.md](docs/evidence-store/README.md) 末尾。
- WFA 包体持久化与商店安装闭环：配置盘 LBA 16 起 5 个 64 KB 槽位保存已安装 WFA 原文（`WFPK0001` 头 + 长度/id/名称/原文件名/SHA-256）；安装/修复后逐扇区回读校验并写盘，卸载擦除头部；ramdisk 无包体时按原文件名从配置盘恢复并重新走 owner 验签。实测最终 ISO：空盘商店完整安装→`[pkg] saved slot=0 len=3248 verify=1`→重启 `[cfg] v3 loaded … wfa=1`、`[pkg] stored=1`、商店“已安装”→无包体测试 ISO 启动同盘 `[wfa] package restored from config disk`→“修复完成”→卸载 `[pkg] erased`、`wfa=0`。证据见 [docs/evidence-wfa-persist/README.md](docs/evidence-wfa-persist/README.md)。边界：包体为固定槽位非文件系统，无原子写/加密，只支持经向导安装的 WFA（当前仅文凡聊天），商店仍不下载包、官网软件仍未适配。

## 设置 › 可选功能

| 项目 | 默认 | 说明 |
| --- | --- | --- |
| 桌面 Dock 栏（液态玻璃） | 不安装 | 开启后任务栏换成底部悬浮 Dock，图标悬停上浮、运行中带小圆点 |
| Windows 命令行（CMD） | 不安装 | `dir` `cls` `ver` `echo` `cd` `type` `ipconfig` `ping` `set` `help` |
| Windows PowerShell | 不安装 | `Get-ChildItem` `Get-Process` `Get-Date` `Write-Output` `Clear-Host` `$PSVersionTable` `Get-ComputerInfo` |
| Linux 命令提示符（bash） | 不安装 | `ls` `cat` `pwd` `uname` `whoami` `ps` `echo` `clear` `df` `date` |
| macOS 终端（zsh） | 不安装 | 同 bash，另有 `sw_vers`，提示符 `wf@wfos ~ %` |

点「下载」后模块写入内存安装位（WFS 只读，暂不落盘），随即可用；命令行窗口支持键盘输入（PS/2 扫描码直读）。

## 2.1.x 高位内存与自动化

- 内核在 `0x100000`、页表在 `0x2000000`、WFS 内存盘在 `0x2100000`；低 1MB 只保留引导阶段，内核不再受 512KB 限制。
- 桌面默认软件双缓冲，按分辨率从高位连续页池分配；不支持时自动回退直接写前缓冲。
- 外部自动化通过 QEMU QMP：`tools/wfos_auto.py` 提供截图、相对移动、点击、按键/输入，详见 [自动化测试通道](docs/自动化测试通道.md)。
- 云端后台 `os.mcwfcc.win` 源码在 `server/os-worker/`；开发者/测试版权限与本轮三栏记录见 [本轮完成记录](本轮完成记录.md)。

## 安全与更新

`设置 › wfOS 的安全与更新` 内显示本机版本、更新源与状态，可手动检查。清单格式为纯文本 key=value：`ver` / `notes`（`|` 分隔）/ `banner` / `3d=0`。内核只走明文 HTTP（80 端口），https 需要 TLS，尚未实现；把清单放自有站点或用 Cloudflare Worker 把 GitHub 内容以 HTTP 反代出来即可。

## 文档

- [2.2 交付与真实边界](docs/2.2-交付与边界.md)：逐项“已完成/部分/未做”、证据索引与交接说明
- [开发指南](docs/开发指南.md)：构建环境、内存布局、模块职责、加功能流程、调试与发版
- [疑难杂症](docs/疑难杂症.md)：开机崩溃、装载错位、卡顿残影、VMware 配置等实测踩坑与解法
- [2.1.0 发布说明](docs/2.1.0.md)
