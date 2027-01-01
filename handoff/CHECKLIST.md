# 交接包检查清单

- [ ] `bash check.sh` 输出 BUILD/RUN/VERSION 三问结果。
- [ ] `dist/SHA256SUMS.txt` 中 ISO、源码包哈希全部匹配。
- [ ] `START-HERE.md` 三步内可运行；`tests/out/` 产生串口日志与桌面截图。
- [ ] 证据图单张 ≤300KB；`evidence/` 下有 README 索引。
- [ ] 包内无 `账号.txt`、无真实 Cloudflare/GitHub 令牌、无管理员口令、无生产私钥。
- [ ] `tools/dev-signing-key.json` 已标注仅开发测试。

## 打包后明文凭据扫描命令

```bash
# 在 handoff 目录执行（按用户提供的敏感串/常见模式扫描，不打印命中内容）
grep -RInE 'cf[u]t_|github_pat_|gh[p]_[A-Za-z0-9]{20,}|pwd=|password[[:space:]]*=[[:space:]]*[^<]' . \
  --exclude='dev-signing-key.json' --exclude='账号.txt' || true
find . -name '账号.txt' -o -name '*token*' -o -name '*cookie*'
```

`tools/dev-signing-key.json` 仅用于开发测试签名，生产必须更换；它不是账号令牌/口令，但不应作为生产私钥。
