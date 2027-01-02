# 镜像清单防回滚（img_ver）实测（2027-01-02 晚）

## 改动
- `tools/sign_image_manifest.py`：签名清单新增 `img_ver=<N>` 字段（默认 2；`WFOS_IMG_VER` 仅供测试旧版本）；仍签名覆盖整段清单原文。
- `boot/uefi/src/main.rs::verify_image`：验签通过后解析 `img_ver`，要求 `img_ver >= 2`（引导器内置最小版本）；缺失或低于最低版本输出 `[uefi] image signature FAIL: image version too old (rollback refused)` 并拒绝启动；成功日志增加 `img_ver=2`。

## 实测（QEMU OVMF / pflash / q35）
1. 正常构建（`WFOS_IMG_VER` 未设，默认 2）：`uefi-normal-v2.serial`：
   - `[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=2f799ed6...`
   - `[boot] uefi_verified=1`、`[kernel] desktop`（启动正常）。
2. 旧版本测试 ISO（`WFOS_SIGNING_KEY=... WFOS_IMG_VER=1 bash build.sh`，owner 合法签名但声明 img_ver=1）：`uefi-oldver-v1-refused.serial`：
   - `[uefi] image signature FAIL: image version too old (rollback refused)`
   - `[uefi] boot refused: system image is not trusted`，未进入内核。
3. 测试后已用默认参数恢复普通构建（`img_ver=2`）。

## 边界
- 防回滚只比较签名清单内声明的 `img_ver` 与引导器内置常量 2；攻击者可替换整个引导器/ISO 时仍不在防护范围（引导器自身未签名、非 Secure Boot）。
- BIOS（SeaBIOS/El Torito）路径仍不验签 `[boot] uefi_verified=0`；无 TPM 度量/证明；无吊销列表/密钥轮换；无单调硬件计数器（回滚保护仅靠 bootloader 最低版本常量）。
- 生产环境需在发布新镜像时提高 `img_ver` 并同步引导器最低版本；新 ISO 只在 build/out，未重发站点/Release。
