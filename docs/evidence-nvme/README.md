# NVMe 驱动与 NVMe 配置盘持久化（2027-01-02）

最终 ISO：sha256 `8b6f52e15c7c0d153e5b440b26225d0bd99d0376805adffeb1320989b65925ba`（2,785,280 B，kernel.bin 561,440 B）。
环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`；`-machine q35` + `-drive file=cfg_nvme.img,format=raw,if=none,id=nvm -device nvme,serial=WFOSNVME,drive=nvm`（1 MB NVMe 命名空间）+ e1000，2560×1600。

## 做了什么

- 新增 `kernel/src/nvme.rs`：
  - 通过 PCI 找 class `01/08/progif 02` 控制器，启用 Memory Space + Bus Master，读 BAR0（64 位，要求高 32 位为 0）。
  - 控制器复位/使能（`CC.EN`、`AQA`、`ASQ/ACQ`、`CSTS.RDY`），Admin 队列深度取 `min(MQES+1, 64)`。
  - Admin 命令：Identify Controller（取型号）、Identify Namespace 1（取 NSZE 与 LBAF/LBADS）。
  - 创建 I/O Completion Queue（qid=1）与 I/O Submission Queue（qid=1，绑定 CQID=1），物理连续、轮询、关中断。
  - I/O 单扇区读（opcode 0x02）/写（opcode 0x01）：PRP1 指向 4 KB 对齐的静态 DMA 缓冲，轮询 CQE Phase Tag，处理队列回绕。
  - 状态/错误通过串口 `[nvme] ...` 输出；初始化失败返回 `None`，回退 AHCI/IDE。
- 接入：
  - `ata.rs`：`Kind` 增加 `Nvme`，`probe()` 顺序为 NVMe → AHCI → IDE；`read/write` 分派到 `nvme::read/write`。
  - `main.rs`：启动日志 `[disk] kind=nvme ...`。
  - `pci.rs`：新增 `DRV_NVME`，class `01/08` 静态匹配为“NVMe 存储”，真实初始化成功后打绑定标记。
  - `drivers/builtin.txt`：`storage-nvme` 从 planned 改为 builtin，清单变为 **内置 6 项 / 规划中 4 项**（规划：xHCI+USB HID、HDA、WiFi、GPU）。
  - 设置 → 设备与驱动：显示内置 6 / 规划 4，`1b36:0010`（QEMU NVMe）绿点“已绑定”并列出 BAR/IRQ。
- 配置盘/持久化直接跑在 NVMe 上：`persist::load()` 通过 `ata::probe()` 拿到 NVMe 盘，LBA0 读写走 NVMe I/O 队列；未改动配置格式（仍为 v3）。

## 实测

### 首次启动（空白 1 MB NVMe）

`serial-nvme-firstboot.log` 关键行：

```
[nvme] ver=0x0000000000010400
[nvme] controller ready
[nvme] sectors=0x0000000000000800
[nvme] lbads=0x0000000000000009
[nvme] io queues ready
[disk] kind=nvme lba48=1 sectors=2048 unallocated=0
[cfg] blank config disk ready
[wfa] 3 PASS / 0 FAIL
[drv] builtin=6 planned=4 owner_sig=1
[pci] devices=7
[drv] bound=2 pci=7
```

- 完成首次欢迎（用户名 `wfos`）后，EULA 触发保存：`[cfg] saved setup=1 wp=0 names=0 mac=0 user=wfos wfa=0`。
- 直接读取 `cfg_nvme.img` 偏移 0：`WFCFG001`，`bytes 8..11 = 03 00 00 00`（v3），证明保存落在 NVMe 介质上。

### 重启同一 NVMe 盘

`serial-nvme-reboot.log` 关键行：

```
[nvme] controller ready
[nvme] sectors=0x0000000000000800
[nvme] io queues ready
[disk] kind=nvme lba48=1 sectors=2048 unallocated=0
[cfg] mouse speed=1.0× natural=1 lines=3 ripple=1
[cfg] v3 loaded setup=1 wp=0 names=0 mac=0 wfa=0 user=wfos
[drv] builtin=6 planned=4 owner_sig=1
[drv] bound=2 pci=7
[cfg] saved setup=1 wp=3 names=0 mac=0 user=wfos wfa=0
```

- 启动恢复 `setup=1 / wp=0 / user=wfos`；随后在设置 → 个性化把壁纸改为第 4 个（wp=3），串口保存成功。
- `nvme-devices.png`：设备与驱动页显示“内置 6 项 · 规划中 4 项”；`1b36:0010 NVMe 存储` 绿点，`IRQ11 BAR0 febf0000`；e1000 也已绑定；ACPI 5 表含 MCFG。
- `nvme-persisted-desktop.png`：重启后进入设置个性化页，紫色壁纸（wp=3）已生效。

### 回归

- IDE + e1000（i440fx）：`serial-ide-regression.log` — `[disk] kind=ide`、`[cfg] v3 loaded`、`[wfa] 3 PASS`、`[drv] bound=2 pci=6`；无 `[nvme]` 日志，说明无 NVMe 时正确回退。
- ich9-ahci + e1000：`serial-ahci-regression.log` — `[disk] kind=sata`、`[cfg] v3 loaded`、`[drv] bound=2 pci=7`。
- UEFI/OVMF 签名启动：`serial-uefi-signed.log` — `[uefi] image signature OK owner=1 kernel_sha256=9c0ab056…`、`[boot] uefi_verified=1`、`[wfa] 3 PASS`、`[drv] builtin=6 planned=4 owner_sig=1`。说明镜像签名链在本轮新内核上仍有效。

## 边界 / 未完成

- 仅支持 **512 字节逻辑块**（`LBADS=9`）；4K LBA 命名空间会拒绝并回退；仅 NVM 命令集、Admin + 一对 I/O 队列、轮询、无中断/MSI-X。
- 只支持单个控制器、单命名空间（NSID 1）、队列深度 ≤64、单页 PRP（每命令 1 个扇区）；未支持 PRP 列表、多页传输、多队列、SR-IOV、电源管理、错误恢复/重置、固件升级。
- 1 MB NVMe 命名空间上实测；未测大容量、多控制器、队列回绕压力（本轮命令数远少于 64）。未测试从 NVMe 启动系统（仍从 ISO 启动，NVMe 作为配置盘）。
- NVMe 只在 SeaBIOS + q35 下验证；UEFI + NVMe 组合未测（UEFI 仅回归了签名启动）。
- 配置盘仍只识别带 `WFCFG001` 魔数或全零且 ≤2 MB 的小盘；普通大 NVMe 盘不会被当作配置盘写入；安装器仍会把配置盘列为安装候选。
- 无 NVMe 时回退 AHCI/IDE 已回归；PCI 枚举仍最多 32 设备、无 ACPI 命名空间。
