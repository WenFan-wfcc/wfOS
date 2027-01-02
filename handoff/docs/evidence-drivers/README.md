# 内置驱动注册表与主人签名清单

日期：2027-01-02。环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`，2560×1600。最终 ISO sha256 `1f21239206f36bdce21be7b5817acc492eec766a15455dddf7764fd197b39db0`（2,781,184 B，含驱动框架 v0）；此前 PCI 枚举版为 `32bf1fbad...`。

> 后续更新：NVMe、USB UHCI、Intel HDA 驱动已接入并转为内置项，清单计数由 5/5 变为 **8 内置 / 2 规划**（规划：WiFi、GPU）；见 `docs/evidence-nvme/`、`docs/evidence-usb-hid/`、`docs/evidence-hda/`。本文件其余内容保留为当时那一轮的历史证据。

## 做了什么

- 新增 `drivers/builtin.txt`：内置/规划驱动清单，格式 `id|类别|名称|状态`。
- 新增 `tools/sign_driver_manifest.py`：构建时用 owner 发布私钥签清单，生成 `kernel/src/driver_manifest.rs`（清单文本 + RSA-2048 PKCS#1 v1.5 SHA-256 签名）。该生成文件不入库。
- 新增 `kernel/src/drivers.rs`：启动时用 `wfa::RELEASE_N/RELEASE_E` 验证清单签名，统计 `builtin`/`planned`；串口输出 `[drv] builtin=5 planned=5 owner_sig=1`。
- 设置新增「设备与驱动」页（原“游戏”占位页）：显示清单签名有效/无效、内置/规划数量、逐项清单与状态；页脚明确“规划=尚未接入，不算已完成”。

## 当前清单

内置（随镜像编译）：VBE/GOP 帧缓冲、PS/2 键鼠、ATA/AHCI 磁盘、Intel e1000 / RTL8139、配置盘 LBA0（设置与 WFA 登记）。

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

## 追加：驱动框架 v0 —— ACPI 表发现、PCI 资源与真实绑定（2027-01-02 晚）

在上一节“枚举+静态匹配”基础上补了三层，仍不是完整驱动框架：

1. **ACPI 表发现**（`kernel/src/acpi.rs`）：扫描 EBDA（0x40E 指向）与 0xE0000–0xFFFFF 找 `RSD PTR `，校验 RSDP、RSDT/XSDT 及每张表的校验和；统计表数量并解析 `APIC`（MADT）里的 LAPIC / IOAPIC / 中断源覆盖（ISO），识别 `HPET`、`MCFG`、`FACP` 是否存在。启动日志：`[acpi] tables=4 xsdt=0 lapic=1 ioapic=1 iso=5 hpet=1 mcfg=0`（SeaBIOS 使用 RSDT）。
2. **PCI 资源发现**（`kernel/src/pci.rs`）：除 vendor/device/class/subclass 外，读取 BAR0–BAR5、IRQ line（0x3C）、command/status（0x04）；`first_bar()` 返回 BAR 编号、地址与 I/O/MMIO 类型（64 位 MMIO 合并高 32 位）。
3. **驱动注册/匹配/真实绑定**：静态匹配规则仍区分 e1000、RTL8139、AHCI 存储、IDE 存储、帧缓冲显示、PCI 总线；新增绑定表，只有驱动真实初始化成功才打点：
   - `net.rs`：e1000/RTL8139 初始化成功（`STATE==1`）→ 网卡驱动绑定；
   - `ahci.rs`：IDENTIFY 成功、容量非零 → AHCI 驱动绑定；
   - `ata.rs`：legacy IDE 探测成功 → IDE 驱动绑定到 class 01/01 的 PIIX IDE 功能。
   启动日志新增 `[drv] bound=2 pci=6`（IDE+e1000）或 `[drv] bound=2 pci=7`（AHCI+e1000）。
4. **设置 → 设备与驱动**：新增 ACPI 摘要行（表数、LAPIC/IOAPIC、HPET）；PCI 行显示 `●/○` 绑定标记、`BARn` + 地址/`IO` 端口、`IRQ`；`●`=驱动已绑定，`○`=仅识别/匹配；最多显示前 7 个设备，超出标注“（前 7）”。

### 实测

- 场景 A（`-drive if=ide` + e1000）：串口 `[acpi] tables=4 xsdt=0 lapic=1 ioapic=1 iso=5 hpet=1 mcfg=0`、`[pci] devices=6`、`[drv] bound=2 pci=6`；`drivers-acpi.png` 显示 `8086:7010` 已绑定为“IDE 存储（PIIX）”（`IRQ- BAR4 IO c040`）、`8086:100e` 已绑定“e1000 网卡”（`IRQ11 BAR0 febc0000`），其余为 `○`。日志 `serial-acpi.log`。
- 场景 B（`-device ich9-ahci` + SATA 盘 + e1000）：串口 `[disk] kind=sata`、`[pci] devices=7`、`[drv] bound=2 pci=7`；`drivers-acpi-ahci.png` 显示 `8086:2922` 已绑定“AHCI 存储”（`IRQ11 BAR4 IO c040`）、`8086:100e` 已绑定“e1000 网卡”、未绑定 `8086:7010` 显示为灰点“IDE 存储”。日志 `serial-acpi-ahci.log`。
- 两个场景均保持 `[drv] builtin=5 planned=5 owner_sig=1`（签名清单仍有效）。

### 仍未做（驱动框架边界）

- 没有 ACPI AML 解释器 / 命名空间（`_CRS`、`_PRT`、电源资源等），没有 PnP、设备电源管理、IRP 式异步 I/O 队列、IOMMU/DMA 资源仲裁、用户态驱动宿主或驱动包加载。
- 绑定是“驱动初始化成功后打点”，不是可插拔驱动模型；一个设备只记录一个驱动；网卡初始化失败不会尝试备用驱动。
- 未匹配设备只显示“无匹配”，不会自动加载驱动；xHCI+USB HID、NVMe、HDA、WiFi、GPU 加速仍为规划/未接入。
- 直接访问物理地址读 ACPI 表（4GiB 恒等映射内），未做表重定位、UEFI 运行时服务或 ACPI 模式切换。
