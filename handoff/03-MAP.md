# 目录地图

| 目录/文件 | 装什么 | 谁生成 | 能否删 |
| --- | --- | --- | --- |
| `START-HERE.md` | 唯一入口 | 人工/交接生成 | 不能 |
| `01..07-*.md` `CHECKLIST.md` | 项目说明、状态、规则、下一步、凭据需求、检查清单 | 交接生成 | 不能 |
| `src/` | 当前可构建源码快照（不含 .git/build 产物/生成物 font.rs/账号.txt） | 从 GitHub main 快照复制 | 不建议；可重新从 dist 源码包解出 |
| `dist/` | ISO、源码 tar.gz/zip、SHA256SUMS.txt | build.sh / git archive / 交接打包 | 可，但运行时镜像需重新构建 |
| `docs/` | 规范与踩坑（开发指南、疑难杂症、wfa-spec、自动化通道、各轮证据 README 副本） | 人工维护 + 证据归档 | 不能 |
| `evidence/` | 各轮 PNG 帧与串口日志，单图 ≤300KB | 测试脚本/截图 | 不能，验收证据 |
| `tools/` | mkwwfa.py、wfos_auto.py、genfont64.py、verify/deploy、qemu_abs.py、vnc_input.py 等 | 人工维护 | 不能，可重新从 src 复制 |
| `tests/` | 冒烟/启动/输入辅助脚本，`tests/out/` 为运行输出可删 | 交接编写/运行生成 | tests 不能删；out 可删 |
| `vm/` | BIOS/UEFI VMware vmx 模板 | 人工维护 | 可复制改路径，不要覆盖原交付 |
| `check.sh` | 三问自检 | 交接编写 | 不能 |
| `src/build/out/`、`build-test/` | 构建产物/宿主编译缓存 | build.sh / 宿主工具 | 可删，重新构建生成 |
| `src/kernel/src/font.rs` | 字体生成物（不在仓库） | `tools/genfont64.py` | 可删，首次构建会重生成（需宿主字体） |
| `src/tools/dev-signing-key.json` | 仅开发测试用 WFA 签名开发密钥 | 项目自带 | 生产必须更换，不可当生产密钥 |
