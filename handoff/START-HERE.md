# START HERE

1. 这是文凡 OS（wfOS）x64：自带引导、内核、WFS 内存盘、图形桌面、WFA 应用包与 Windows PE 兼容层实验。
2. 当前基线：**2.2 开发线（2027-01-03 构建）**，GitHub `WenFan-wfcc/wfOS` `main`（最新提交见 `git log` / GitHub）。镜像：`dist/wfos-x64.iso`，2,936,832 B，sha256 `920916c83453dd35c25bb009c145f4d6b59e2062b872b3b9b36f3a297418df7d`；kernel 628,064 B sha256 `2a24139398f07ffe8cf64b83bec08216b1458efe1b3cd3a0752a170e0d73b7b8`。
3. 代码在 `src/`，可发布镜像与校验在 `dist/`，规范/踩坑/交付边界在 `docs/`（**先读 `docs/2.2-交付与边界.md`**），证据在 `docs/evidence-*` 与 `evidence/`。
4. 看到桌面的最快命令（QEMU 不在 PATH 时先读 `04-BUILD.md`）：

```bash
bash tests/run_qemu_seabios.sh
```

脚本用 SeaBIOS 启动 `dist/wfos-x64.iso`，日志/截图在 `tests/out/`。

## 重要提醒

- **目标未全部完成**：微信/QQ/WPS/钉钉/抖音仍不能运行（仅实载记录过抖音官方下载器失败点）；HDA 无录音/通用 codec；EHCI、xHCI Hub/热插拔/USB3、BIOS 镜像验签/TPM/Secure Boot、真实硬件/VMware 未完成。详见 `docs/2.2-交付与边界.md`。
- 生产签名只认 owner 发布密钥；**owner 私钥不在本包内**（在服务器 `/root/owner-keys/`，绝不可打包/入库）。缺私钥时构建会回退开发密钥并警告，生产内核会拒绝。
- 构建/签名/接线规则见 `05-RULES.md`；状态数字见 `02-STATUS.md`；凭据需求见 `07-CREDENTIALS.md`（不含真实值）。
- 默认构建在 SeaBIOS 路径告警后允许启动；如需安全侧严格拒绝未验签 BIOS 路径，使用 `WFOS_REQUIRE_UEFI=1` 构建。

## 支持与关注
- 爱发电主入口（新账号 `wfccpan`）：<https://ifdian.net/a/wfccpan>；旧 `WenFan_wfcc` 仅备用：<https://afdian.com/a/WenFan_wfcc>
- B 站主页：<https://space.bilibili.com/3546867283528001>
- 赞助/网盘扩容/定制：<https://pay.mcwfcc.win/>（未实名/收款方式待站长本人完善；不虚报收入）
