# 给接手者的规矩

1. **没实测不许说完成**：说“完成/通过”必须给截图帧、串口日志或 sha256；没做/没验单列。当前目标**未全部完成**，不要对外声称已支持微信/QQ/WPS/钉钉/抖音。
2. **只走 `bash build.sh`**，不要单独 cargo 拼内核/镜像；不要绕过打包脚本手改 `build/out`。
3. 内核体积/内存盘/布局数字以 `02-STATUS.md` 为准；不要把旧文档的 `0x10000`/512,000 B 上限当现状。
4. 动内核布局或引导前读 `docs/疑难杂症.md` 第 1/4/5 条；改完至少 QEMU SeaBIOS 与 OVMF 启动并留串口日志。
5. 凭据：`M:\WFOS\文凡OS-2.1.0\账号.txt` 由用户维护，**禁止删除/移动/改内容**，不得进 git/handoff；真实令牌/口令只放环境变量或临时文件，用完撤销；**owner 私钥** `M:\WFOS\owner-keys\wfos-release-key.json` 绝不可入库/打包/截图；`tools/dev-signing-key.json` 仅开发测试，生产必须 owner 密钥。
6. 证据命名 `<环境>-<主题>-<状态>.png`，放 `docs/evidence-*/`；单图尽量 ≤300KB；每个证据目录有 README 写明环境/PASS-FAIL/边界。新增证据请同步到 handoff 的 `evidence/`。
7. 提交规范：`<type>(<scope>): <中文摘要>`；禁止提交 `账号.txt`、真实令牌、`owner-keys/`、`build/out`、`target`、`font.rs`、生成文件（`driver_manifest.rs`/`store_catalog.rs` 已 gitignore）。
8. 不推翻已实测通过的 WFA 验签/安装向导、输入、桌面网格/图标、UEFI 签名启动、NVMe/IDE/AHCI/USB HID 行为；改动失败要么修要么在完成记录写“未通过”。
9. 签名信任根：WFA/驱动清单/商店目录/镜像清单都用同一 owner RSA-2048 公钥；换钥需同时更新 `wfa_key.rs`、重新构建发布。BIOS 路径尚未验签（`uefi_verified=0`），不要把它当安全启动。
10. 收尾时更新 `02-STATUS.md`、`docs/2.2-交付与边界.md`、`本轮完成记录.md` 与证据索引。
