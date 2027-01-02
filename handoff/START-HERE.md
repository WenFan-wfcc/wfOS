# START HERE

1. 这是文凡 OS（wfOS）x64：自带引导、内核、WFS 内存盘、图形桌面、WFA 应用包与 Windows PE 兼容层实验。
2. 当前基线：**2.2 开发线**，GitHub `WenFan-wfcc/wfOS` `main` 提交 `1cd54c4`（2027-01-02）。最终 ISO：`dist/wfos-x64.iso`，sha256 `c50b5f4a0e7ff824c26ddb7ed859ba8fdb5f5ac0a313faeaca31a79bcb12f5d5`（即 `wfos-hda.iso`，2,799,616 B）。
3. 代码在 `src/`，可发布镜像与校验在 `dist/`，规范/踩坑/交付边界在 `docs/`（**先读 `docs/2.2-交付与边界.md`**），证据帧在 `evidence/`。
4. 看到桌面的最快命令（QEMU 不在 PATH 时先读 `04-BUILD.md`）：

```bash
bash tests/run_qemu_seabios.sh
```

脚本用 SeaBIOS 启动 `dist/wfos-x64.iso`，日志/截图在 `tests/out/`。

## 重要提醒

- **目标未全部完成**：国民级软件（微信/QQ/WPS/钉钉/抖音）只登记了官网来源，**没有适配、当前不能运行**；完整驱动框架、WFS 可写、BIOS 引导验签、xHCI/EHCI、WiFi/GPU 仍未完成。Intel HDA 已接入但仅限 QEMU `hda-output` codec + 启动三音提示音（固定 48k/16-bit/立体声），无通用 PCM/录音/音量接口。详见 `docs/2.2-交付与边界.md`。
- 生产签名只认 owner 发布密钥；**owner 私钥不在本包内**（在 `M:\WFOS\owner-keys\`，绝不可打包/入库）。缺私钥时构建会回退开发密钥并警告，生产内核会拒绝。
- 构建/签名/接线规则见 `05-RULES.md`；状态数字见 `02-STATUS.md`；凭据需求见 `07-CREDENTIALS.md`（不含真实值）。

## 支持与关注
- 爱发电主入口（新账号 `wfccpan`）：<https://ifdian.net/a/wfccpan>；旧 `WenFan_wfcc` 仅备用：<https://afdian.com/a/WenFan_wfcc>
- B 站主页：<https://space.bilibili.com/3546867283528001>
- 赞助/网盘扩容/定制：<https://pay.mcwfcc.win/>（未实名/收款方式待站长本人完善；不虚报收入）
