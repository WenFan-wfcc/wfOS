# 内置驱动注册表与主人签名清单

日期：2027-01-02。环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`，2560×1600。最终 ISO sha256 `869503748f0d0ca894dec894d301b2624765038963dd5e1a8bf85f5dbdb21e74`（2,770,944 B）。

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
