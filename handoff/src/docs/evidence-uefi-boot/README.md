# 镜像签名与 UEFI 启动验签（2027-01-02）

最终 ISO：sha256 `f8aeafa0ee6079960f89d291cef184a401e2c07ae827c6dfd669c4c3819722ea`（2,781,184 B，kernel.bin 559,096 B）。
测试环境：QEMU 7.2.22；UEFI 路径用 OVMF `edk2-x86_64-code.fd` + `edk2-i386-vars.fd`，`-machine q35`；BIOS 路径用 SeaBIOS + IDE 盘 + e1000；`-m 512 -vga std`。

## 做了什么

1. **镜像签名清单** `tools/sign_image_manifest.py`
   - 输入 `kernel.bin`、`ramdisk.wfs`，生成 `build/out/image.sig`（485 B）。
   - 清单原文：
     ```
     format=WFIMG001
     kernel_sha256=<64 hex>
     kernel_size=<字节数>
     ramdisk_sha256=<64 hex>
     ramdisk_size=<字节数>
     ```
   - 用 owner 发布私钥做 RSA-2048 PKCS#1 v1.5 / SHA-256 签名；文件布局：`WFIMG001`(8) + version u32 + payload_len u32 + payload + 256 字节签名。没找到 owner 密钥时会回退 dev 密钥并警告——UEFI 引导器只信 owner 公钥，会拒绝启动。
2. **UEFI 引导器启动验签**（`boot/uefi/src/main.rs`）
   - 从同一 FAT 分区读 `image.sig`，用 owner 公钥验签；公钥直接复用 `kernel/src/wfa_key.rs`，RSA 验签代码直接复用 `kernel/src/rsa.rs`，SHA-256 是 `boot/uefi/src/crypto.rs` 的同一实现副本。
   - 验签通过后，再对已加载到 `0x100000` 的内核与 `0x2100000` 的内存盘做 SHA-256，并与签名清单里的大小/哈希逐一比对；全部一致才继续建页表、退出 Boot Services、跳转内核。
   - 任一失败：串口打印明确原因与 `[uefi] boot refused: system image is not trusted`，随后 `hlt` 停住，**不执行内核**。
   - 通过后写 `BOOTINFO+48=1`；内核启动日志打印 `[boot] uefi_verified=1`。
   - 内存盘加载上限从 `0xAC00` 调到 `0x40000`，UEFI 与 BIOS 现在都加载完整 45,056 字节 `ramdisk.wfs`（此前 UEFI 截断到 44,032 字节）。
   - UEFI 引导器同时把固件 ACPI 配置表的 RSDP 地址写入 `BOOTINFO+56`，内核 `acpi.rs` 优先使用该提示；OVMF q35 下从 `tables=0` 修复为 `tables=6`（含 HPET、MCFG）。BIOS 路径此字段为 0，仍走 EBDA/0xE0000 扫描。
3. **构建顺序**：`build.sh` 在内存盘生成后调用 `sign_image_manifest.py`，再构建 UEFI 引导器、`mkfat.py`（把 `image.sig` 写进 EFI 分区）、`mkimg64.py`。
4. `boot/src/stage2.asm` 把 `BOOTINFO+48` 与 `+56` 清零，BIOS 路径不伪造“已验签”。

## 实测

### 1) 正常启动（owner 签名）

UEFI（OVMF q35）串口关键行：

```
[uefi] image signature OK owner=1 kernel_sha256=7c9b9ea2040fa8b4e8b999692b708f520be97d475d5a3f1f2761b281d4497730 ramdisk_sha256=32ab9ffeeba6086667d92c670bf168835c259ed6074568db32432eb11bc1b8b1
[uefi] acpi_rsdp=0x000000001f77e000
kernel: long mode, 4GiB identity map, PML4 user window
[wfa] 3 PASS / 0 FAIL
[drv] builtin=5 planned=5 owner_sig=1
[boot] uefi_verified=1
[catalog] builtin=9 wfa=1 official=5 owner_sig=1
[acpi] tables=6 xsdt=0 lapic=1 ioapic=1 iso=5 hpet=1 mcfg=1
```

- 日志：`serial-uefi-verified.log`。
- `uefi-verified-desktop.png`：OVMF 2048×2048 下界面已起来（停在“开发者计划”弹窗；串口已证明内核完整启动）。UEFI 路径的完整桌面交互未逐项回归。

BIOS（SeaBIOS，IDE 盘 + e1000）串口关键行：

```
kernel: long mode, 4GiB identity map, PML4 user window
[wfa] 3 PASS / 0 FAIL
[drv] builtin=5 planned=5 owner_sig=1
[boot] uefi_verified=0
[catalog] builtin=9 wfa=1 official=5 owner_sig=1
[pci] devices=6
[acpi] tables=4 xsdt=0 lapic=1 ioapic=1 iso=5 hpet=1 mcfg=0
[drv] bound=2 pci=6
```

- 日志：`serial-bios-unverified.log`；`bios-unverified-desktop.png` 为正常桌面。
- 说明：BIOS 路径**没有**镜像验签，`uefi_verified=0` 是对真实状态的报告。

### 2) 篡改用例（全部被 UEFI 引导器拒绝，内核未启动）

| 用例 | 构造方式 | 串口结果 | 日志 |
|---|---|---|---|
| 内核被改 | 翻转 `kernel.bin` 偏移 `0x2000` 一字节，清单仍为 owner 签名 | `FAIL: kernel SHA-256 mismatch (tampered?)` → `boot refused` | `serial-tamper-kernel.log` |
| 内存盘被改 | 翻转 `ramdisk.wfs` 偏移 `0x400` 一字节 | `FAIL: ramdisk SHA-256 mismatch (tampered?)` → `boot refused` | `serial-tamper-ramdisk.log` |
| 非 owner 签名 | 用 `tools/dev-signing-key.json` 重签清单（内核/内存盘未改） | `FAIL: not signed by owner release key` → `boot refused` | `serial-tamper-devkey.log` |

- 三份篡改日志中均**没有** `kernel: long mode` / `[boot] uefi_verified`，证明拒绝发生在跳转内核之前。
- 篡改 ISO 副本（仅本机，未入库）：`M:\WFOS\build-test\tamper\tamper-kernel.iso`、`tamper-ramdisk.iso`、`tamper-devkey.iso`。可由 `tools/sign_image_manifest.py` + `mkfat.py` + `mkimg64.py` 重放。

## 边界 / 未完成（重要）

- **UEFI 引导器自身没有签名，也没有被固件 Secure Boot 验证**；它只负责验内核/内存盘。能替换 `BOOTX64.EFI` 的攻击者可绕过整个校验。本次没有做 Secure Boot 签名/登记、没有把引导器纳入签名链。
- **BIOS（SeaBIOS/El Torito）路径不验签**，仍直接加载内核；因此整条“启动链”目前只在 UEFI 路径成立，BIOS 是绕过面。要做到强制，需 BIOS 验签或策略上禁用 BIOS 启动。
- 没做 TPM 度量/证明、没做回滚保护/版本单调计数/吊销列表；旧版本签名镜像仍可启动；换钥需重新发布并替换 `wfa_key.rs`。
- 清单与签名放在同一个可写 FAT 分区（`efi.img`），安全依赖“没有 owner 私钥无法伪造签名”；防不了整盘替换为另一套攻击者自签 loader。
- 未实现多签名/阈值签名、离线吊销；owner 私钥仍是本机文件 + ACL。
- UEFI 路径只验证了“能启动到界面”，未逐项回归设置/商店/输入等桌面交互；BIOS 路径回归了输入、WFA、驱动清单、商店目录、ACPI、PCI 绑定日志。
