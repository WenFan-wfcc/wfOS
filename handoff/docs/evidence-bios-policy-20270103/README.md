# BIOS 启动路径明确策略（默认警告 / WFOS_REQUIRE_UEFI=1 禁用未验签路径）实测（2027-01-03）

## 改动
- `kernel/src/main.rs`：新增编译期策略 `REQUIRE_UEFI`（由自定义 cfg `wfos_require_uefi` 控制）：
  - 在 kmain 最早期读取 BootInfo：`uefi_ok = magic == 0x34464857 && verified != 0`（verified 仅在 UEFI 引导器通过 owner RSA/SHA-256 镜像验签后写入）。
  - `REQUIRE_UEFI && !uefi_ok`：串口输出 `[boot] policy=require-uefi: BIOS/unsigned image path refused` 并 `cli/hlt` 停机，不进入内核初始化/桌面。
  - `!REQUIRE_UEFI && !uefi_ok`：输出 `[boot] policy=allow-unsigned-bios (BIOS path has no image signature)` 警告后继续（保持现有 SeaBIOS 可用性）。
  - UEFI 已验签路径无需额外提示（后续仍有 `[boot] uefi_verified=1`）。
- `build.sh`：支持 `WFOS_REQUIRE_UEFI=1` 环境变量，向 kernel 的 RUSTFLAGS 添加 `--cfg wfos_require_uefi`；未设置时行为不变。

## 实测（PASS）
- 环境：QEMU 7.2.22 SeaBIOS TCG `-machine q35 -m 192 -nic none -vga std -display none`；OVMF `/usr/share/OVMF/OVMF_CODE_4M.fd + OVMF_VARS_4M.fd`。
- 普通构建（策略关闭，最终构建）：
  - SeaBIOS（`serial-normal-seabios.log`）：`[boot] policy=allow-unsigned-bios (BIOS path has no image signature)`，随后 `[wfs] write 3 PASS / 0 FAIL`、`[wfa] 3 PASS / 0 FAIL`、`[boot] uefi_verified=0`、`[kernel] desktop`。
  - OVMF（`serial-normal-ovmf.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=28180faa...`、`[wfs] write 3 PASS`、`[boot] uefi_verified=1`、`[kernel] desktop`（无 allow-unsigned 警告）。
- 严策略构建 `WFOS_REQUIRE_UEFI=1`（临时测试 ISO `/tmp/pol-strict.iso`，未入库/未发布；kernel sha256 `fe0993b60c9b188f913ba6c38283cfc23b2f1b546b8bde73393bc3ba2a26f487`，ISO sha256 `14079240e1929015fa211c13b94a442ae48e3ec1986228e956e4da4b24ca2ce9`）：
  - SeaBIOS（`serial-strict-seabios-refused.log`）：启动后打印 `[boot] policy=require-uefi: BIOS/unsigned image path refused` 后停机，无 `[kernel] desktop`、无 WFS/WFA 自检（证明整条 BIOS 路径被策略拒绝）。
  - OVMF（`serial-strict-ovmf.serial`）：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=fe0993b6...`、`[wfs] write 3 PASS`、`[boot] uefi_verified=1`、`[kernel] desktop`，严策略下 UEFI 验签路径正常启动。
- 最终恢复普通构建：kernel 625,648 B sha256 `28180faa24132bfaa4a8c8567582acc0ab4826d2800043eff49a2b6f921ebbfe`；ISO 2,934,784 B sha256 `7ad4e1378aaecebcb2ef99315a72ee8fde1143a212aebc4b48d370024d234160`；ramdisk 131,072 B sha256 `584bb56439d2c87c9294040af3bc211470e51d7c16091ad1c7771fe8666d7879`。

## 边界
- 默认构建仍允许未验签 BIOS 启动（仅告警）；`WFOS_REQUIRE_UEFI=1` 构建才强制拒绝 BIOS。严策略临时 ISO 未保留在仓库/发布，需按上述环境变量重新构建。
- BIOS 路径本身仍无镜像签名验签（没有可用的 BIOS 信任锚/验证代码）；本策略是“显式禁用未验签路径 + 告警”的诚实边界，不等同于 BIOS Secure Boot/TPM 度量；引导器自身/整盘替换攻击不在 UEFI 保护范围内；无 TPM、吊销、密钥轮换。
- UEFI 验签仍为现有实现（owner RSA-2048/SHA-256、img_ver 防回滚、引导器非 Secure Boot 签名）。
