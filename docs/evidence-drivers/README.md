# 内置驱动注册表与主人签名清单

日期：2027-01-02。环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`，2560×1600。最终 ISO sha256 `32bf1fbadb517c3eaa64f1f4144fe79e1a1afeb1cf6e90df94ce8d0d9db75036`（2,777,088 B）。

## 做了什么

- 新增 `drivers/builtin.txt`：内置/规划驱动清单，格式 `id|类别|名称|状态`。
- 新增 `tools/sign_driver_manifest.py`：构建时用 owner 发布私钥签清单，生成 `kernel/src/driver_manifest.rs`（清单文本 + RSA-2048 PKCS#1 v1.5 SHA-256 签名）。该生成文件不入库。
- 新增 `kernel/src/drivers.rs`：启动时用 `wfa::RELEASE_N/RELEASE_E` 验证清单签名，统计 `builtin`/`planned`；串口输出 `[drv] builtin=5 planned=5 owner_sig=1`。
- 设置新增「设备与驱动」页（原“游戏”占位页）：显示清单签名有效/无效、内置/规划数量、逐项清单与状态；页脚明确“规划=尚未接入，不算已完成”。

## 当前清单

内置（随镜像编译）：VBE/GOP 帧缓冲、PS/2 键鼠、ATA/AHCI 磁盘、Intel e1000 / RTL8139、配置盘 LBA0（四项设置持久化）。

规划中（尚未接入）：xHCI + USB HID、NVMe、Intel HDA 播放、WiFi 802.11、GPU 2D/3D 加速。

## 实测

- 串口：`[wfa] 3 PASS / 0 FAIL`、`[drv] builtin=5 planned=5 owner_sig=1`。
- `drivers-settings.png`：设置 → 设备与驱动，显示“主人发布签名有效”“内置 5 项 · 规划中 5 项”和逐项列表；PASS。
- `serial-drivers.log`：对应启动串口日志。

## 边界 / 未做

- 这是**驱动注册表 + 签名清单**，不是完整驱动框架；尚未实现通用设备树、IRP 式异步 I/O 请求、PnP/电源管理、IOMMU/DMA 仲裁、驱动隔离宿主。
- 只列出并签名当前真实内置的 5 项；USB HID/NVMe/HDA/WiFi/GPU 等仍为规划，未接入。
- 清单签名覆盖的是“内置驱动列表”，不是每个驱动二进制；内核镜像/引导链本身尚未签名验签。
- 未实现可选驱动商店/驱动包安装/回滚、吊销列表或多公钥槽位。

## 追加：PCI 设备枚举与驱动匹配（2027-01-02 晚）

- 新增 `kernel/src/pci.rs`：通过 0xCF8/0xCFC 枚举 PCI 配置空间（bus 0–15，支持 multifunction），记录 vendor/device/class/subclass，最多 32 个设备。
- 静态匹配当前内置路径：Intel e1000（8086:100E/100F/10D3/15B8/15B7/15B9）→ e1000 网卡；RTL8139（10EC:8139）→ RTL8139 网卡；class 01/01 或 01/06 → ATA/AHCI 存储；class 03 → 帧缓冲显示；class 06 → PCI 总线；其余“无匹配”。
- 启动串口新增 `[pci] devices=N`；设置 → 设备与驱动页底部显示 PCI 设备 vendor:device 与匹配结果（最多前 6 个）。
- 实测（QEMU 加 `-netdev user,id=n0 -device e1000,netdev=n0`）：串口 `[pci] devices=6`；`drivers-pci.png` 显示 8086:1237 PCI 总线、8086:7000 PCI 总线、8086:7010 ATA/AHCI 存储、8086:7113 PCI 总线、1234:1111 帧缓冲显示、8086:100e e1000 网卡；日志 `serial-pci.log`。
- 边界：这是设备枚举+静态匹配，不是完整驱动框架；无 ACPI 命名空间、资源仲裁（MMIO/IRQ/DMA）、IRP 式异步 I/O、PnP/电源管理、IOMMU 或用户态驱动宿主；未匹配设备只显示“无匹配”，不会自动加载驱动；NVMe/HDA/xHCI 等仍为规划。
