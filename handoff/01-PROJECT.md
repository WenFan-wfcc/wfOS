# 项目是什么

文凡 OS（wfOS）是自研 x64 桌面操作系统教学/实验项目：从 BIOS/UEFI 引导开始，完成内核、WFS 内存盘、图形桌面、WFA 应用包、PE 兼容层，并逐步补齐驱动、持久化、签名信任链与商店。

## 2.2 阶段新增组成

- `src/boot/`：BIOS MBR/stage2 + **UEFI 引导器启动验签**（`image.sig`，owner 公钥，内核+内存盘 SHA-256 比对）。
- `src/kernel/src/`：`persist.rs`（配置盘 v3 + WFA 包体槽）、`nvme.rs`、`uhci.rs`（UHCI + HID + hub）、`hda.rs`（Intel HDA 音频）、`acpi.rs`、`pci.rs`、`drivers.rs`、`catalog.rs`、`drivers/`、`store/`。
- `src/drivers/builtin.txt`：内置 8 项 / 规划 2 项的 owner 签名驱动清单。
- `src/store/catalog.txt`：商店三层签名目录（内置 9 / 已支持 WFA 1 / 官网软件 5，官网项仅登记来源）。
- `src/tools/sign_image_manifest.py`、`sign_driver_manifest.py`、`sign_store_catalog.py`：owner 私钥签镜像/驱动清单/商店目录。
- `src/tools/mkfat.py`、`mkimg64.py`、`mkwwfa.py` 等镜像/WFA 打包工具。
- `src/server/os-worker/`：Cloudflare Worker 后台（历史功能）。
- `docs/`：规范、踩坑、交付边界、各轮证据索引；`evidence/`：截图/串口/磁盘检查。

## 硬约束

- 高位布局：内核 `0x100000`、页表 `0x2000000`、WFS 内存盘 `0x2100000`、页池 `0x2400000` 起、`.bigbss` `0xE00000`；低 1MB 只留引导。
- 只通过 `bash build.sh` 构建（见 `docs/疑难杂症.md` 第 6 条）。
- WFA / 驱动清单 / 商店目录 / 镜像清单都必须 owner 签名；dev 密钥不被生产内核信任。
- 云更新/权限校验必须真实请求后台，不可静默放行。
- `账号.txt`、owner 私钥、真实令牌/口令不得进仓库、证据或 handoff。
