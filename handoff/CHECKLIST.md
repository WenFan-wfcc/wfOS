# 交接包检查清单（2.2）

- [ ] `bash check.sh` 输出 BUILD/RUN/VERSION 三问结果。
- [ ] `dist/SHA256SUMS.txt` 中 ISO 哈希匹配（`c50b5f4a0e7ff824c26ddb7ed859ba8fdb5f5ac0a313faeaca31a79bcb12f5d5`）。
- [ ] `bash tests/run_qemu_seabios.sh` 进桌面，`tests/out/` 有串口/截图。
- [ ] 包内无 `账号.txt`、无真实令牌、无 `owner-keys/` 私钥。
- [ ] `docs/2.2-交付与边界.md` 已读：目标未全部完成，官网软件未适配运行。
- [ ] `tools/dev-signing-key.json` 仅开发测试；生产签名使用仓库外 owner 私钥。
- [ ] 证据图单张尽量 ≤300KB；每个 `evidence/` 子目录有 README。
- [ ] 音频：`docs/evidence-hda/hda-chime.wav` 非静音（峰值/RMS/分段频率见 `wav-analysis.txt`）；无 HDA 时 `[hda] ready=0`。

## 打包后明文凭据扫描（在 handoff 根目录执行）

```bash
find . -name '账号.txt' -o -name 'wfos-release-key.json' -o -name 'token.txt' -o -name 'cookies.json'
grep -RInE 'cf[u]t_|github_pat_|gh[p]_[A-Za-z0-9]{20,}' . \
  --exclude='dev-signing-key.json' --exclude='*.png' --exclude='*.iso' || true
```
