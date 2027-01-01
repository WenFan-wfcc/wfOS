# 凭据需求（不包含任何真实值）

| 凭据 | 用途 | 用户维护位置/获取方式 | 什么时候需要 |
| --- | --- | --- | --- |
| GitHub 账号记录（用户名/邮箱/口令） | 登录 GitHub 建临时推送令牌、创建/更新 Release | 用户自行维护的 `M:\WFOS\文凡OS-2.1.0\账号.txt`；保持原位，不复制进本包、不入 git、不建议删除 | 需要 git push 或 GitHub API 写操作时向用户确认使用 |
| GitHub 临时 PAT（repo 写权限） | 推送 main / 上传 Release 资产 | 运行时由用户提供或登录后临时创建；只放环境变量/临时文件，用完撤销 | 推送/发布时 |
| Cloudflare API 令牌（Account 0fce916424fbee11649d83c8f175c055，Worker os / KV / R2） | 部署 `os.mcwfcc.win` Worker、更新测试版 R2 对象 | 运行时由用户提供，只放环境变量 `CF_API_TOKEN` | 部署后台/更新测试包时 |
| os.mcwfcc.win 管理员账号口令 | 后台登录、/api/admin/* | 运行时由用户提供到 `WFOS_ADMIN_PW`，只在内存使用 | 后台验证/管理 |
| WFA 开发签名私钥 | 开发测试包签名 | `tools/dev-signing-key.json`（仓库自带，仅开发测试，生产必须更换） | 本地打包签名；不得当生产发布密钥 |

注意：`src/` 与 `docs/` 中不含真实令牌或口令；`tools/dev-signing-key.json` 是已知的开发测试密钥，不是生产秘密。任何真实凭据泄露后应立即撤销/轮换。
