# 云端邮箱 wfcc@mcwfcc.win 证据（2027-01-02）

- 方案：Cloudflare Email Worker `wfcc-mail` + KV 命名空间 `wfcc-mail`；wfcc 规则 action=worker（保留 `message.forward("p123183120@outlook.com")`）；wenfan 规则与 catch-all drop 未改。
- 读取：`/root/mail/read_mail.py`（仓库副本 `tools/cloud-mail/read_mail.py`），说明 `/root/mail/README.md`；凭据 `/root/mail/config.json`（600，未入库）。
- 实测：2027-01-02 21:56:39 CST 真实外部邮件（account@mail.afdian.com，6 位验证码）写入 KV；Cloudflare Workers 分析 13:56:51Z 调用 status=success/errors=0；`read_mail.py --code` 成功提取验证码（具体验证码不写入文档）。
- 边界：未登录 Outlook 验证转发落箱（forward 未抛错且调用成功）；KV 保留 60 天；临时测试 destination/MX/25 sink/验证 Worker 已清理，线上不监听 25 端口。
- 备份/快照：`/root/mail/cf-routing-backup.json`、`/root/mail/cf-dns-backup.json`、`/root/mail/cf-routing-current.json`（600）。
