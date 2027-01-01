# 给接手 AI 的规矩

1. **没实测不许说完成**。说“完成/通过”必须同时给出证据：截图帧、串口日志或 sha256；没做/没验单列。
2. **只走 `bash build.sh`**，不要单独 cargo 拼内核/镜像（疑难杂症第 6 条）；不要绕过打包脚本手改 `build/out`。
3. 内核体积、内存盘容量、内存布局数字一律以 `02-STATUS.md` 为准，不引用旧文档/旧截图里的 `0x10000`/`0x8D000`/`0x98000`/512,000 B 上限。
4. 动内核布局或引导前先读 `docs/疑难杂症.md` 第 1、4、5 条；改完至少 QEMU SeaBIOS 与 OVMF 启动到桌面并留串口日志。
5. 凭据：`账号.txt` 由用户自行维护，禁止删除/移动/改内容；不得进 git、不得打进入 handoff 包。云令牌只从用户索取并只放环境变量，禁止写仓库、截图、文档、证据、README。`tools/dev-signing-key.json` 仅开发测试，生产必须更换。
6. 证据文件命名：`<环境>-<主题>-<状态>.png`（如 `qemu-seabios-wizard-1-welcome.png`、`before-old-layout-2560x1600.png`）；放 `evidence/<主题>/` 或仓库 `docs/evidence-*/`；单图 ≤300 KB；配套 README 每行写测试项/环境/PASS-FAIL/说明或误差。
7. 提交规范：小步提交，commit message 用 `<type>(<scope>): <中文摘要>`，如 `feat(desktop): ...`、`fix(wfa): ...`、`docs(handoff): ...`；禁止提交 `账号.txt`、真实令牌、口令、`build/out`、`target`、`font.rs`、临时 VM 大文件。
8. Release 规范：稳定可交付才打 tag；Release 必须含 `wfos-<ver>-x64.iso`、源码 tar.gz/zip、`SHA256SUMS.txt`；更新 Release 说明和校验值；不覆盖旧 Release 标签除非是明确的发布事故修复。
9. 不推翻已实测通过的后台、高位内存布局、WFA 验签与安装向导；新改动失败要么修要么在完成记录写清“没过”。
10. 每次收尾更新 `02-STATUS.md`/本轮完成记录，并检查 `check.sh` 与可复现命令。
