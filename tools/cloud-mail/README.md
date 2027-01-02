# 云端邮箱 `wfcc@mcwfcc.win`（收验证码）

2027-01-02 实测落地。云端 AI（以及本机脚本）可读取发往 `wfcc@mcwfcc.win` 的邮件与验证码；**原有 `wfcc@mcwfcc.win → p123183120@outlook.com` 转发通过 Worker 继续保留**，`wenfan@mcwfcc.win → p123183120@outlook.com` 规则未改动，catch-all 仍为 drop。

## 架构（Cloudflare Email Worker + KV，不依赖本机 25 端口）

1. Email Routing 规则（zone `mcwfcc.win`，rule id `e32c390e5663404580e39ec28aa16d1a`）：
   - 匹配 `to = wfcc@mcwfcc.win`，动作改为 `worker: ["wfcc-mail"]`。
   - Worker `wfcc-mail` 收到邮件后：
     - 把原始 MIME、解析后的主题/正文/HTML/头信息写入账户 KV 命名空间 `wfcc-mail`（`bb736315108c40ca99fff97aee03c8f4`），key 为 `mail:<ts>-<rand>`，保留 60 天，metadata 含 from/to/subject/date/preview。
     - 调用 `message.forward("p123183120@outlook.com")`（该地址在 CF 账户已验证），保持原有 Outlook 转发。
   - Worker 也提供带令牌的只读 HTTP API/网页：
     - `GET /`（`?token=<MAIL_TOKEN>`）：简易收件箱网页（用户可读）。
     - `GET /api/mails?limit=N`：邮件摘要列表。
     - `GET /api/mail?id=<id>`：单封完整 JSON（`text`/`html`/`raw_b64`）。
     - `GET /api/latest?to=...`：最新一封。
     - `GET /api/code?limit=N`：从最近邮件提取候选验证码。
     - 未带正确令牌返回 401；`Authorization: Bearer <MAIL_TOKEN>` 或 `?token=` 均可。
2. `wenfan@mcwfcc.win → p123183120@outlook.com` 保持原 forward 规则；catch-all 仍为 drop。

## 凭据与文件（均 600，不入库/不打印）

- `/root/mail/config.json`：`worker_url`、`kv_namespace_id`、`worker_token`（用于读取 API；worker 内以 `plain_text` 绑定 `MAIL_TOKEN`）、`mail_forward_to` 等。**不要复制进仓库/handoff/日志。**
- `/root/.cf-api-token`：Cloudflare API 令牌（原有，600），用于管理 Worker/KV/规则。**不要打印/入库。**
- `/root/mail/cf-routing-backup.json`：改动前 Email Routing / rules / addresses 备份。
- `/root/mail/cf-dns-backup.json`：改动前 DNS 备份。
- `/root/mail/worker.js`：Worker 源码（已部署到 `wfcc-mail`，地址 `https://wfcc-mail.zz1123.workers.dev`）。
- `/root/mail/read_mail.py`：本机读取脚本（标准库，无第三方依赖）。

## 读取方式（给云端 AI 的命令）

```bash
# 最近邮件摘要
python3 /root/mail/read_mail.py --list --limit 10

# 最新一封（解析后的主题/正文/验证码候选）
python3 /root/mail/read_mail.py --latest

# 最近 N 封里提取验证码（推荐，等待验证码时反复执行）
python3 /root/mail/read_mail.py --code --limit 5

# 只看发给某个地址的邮件/验证码
python3 /root/mail/read_mail.py --code --to wfcc --limit 10

# 保存最新一封 .eml 到 /root/mail/inbox/（600）
python3 /root/mail/read_mail.py --latest --save

# JSON 输出
python3 /root/mail/read_mail.py --code --limit 5 --json
```

脚本从 Worker API 读取，经 Python `email` 解析 MIME（支持 base64/quoted-printable/HTML-only 回退），从主题+正文提取 4–8 位数字验证码（排除 19xx/20xx 年份）并给出上下文。读取脚本不会打印 `worker_token`。

用户浏览器可读方式：`https://wfcc-mail.zz1123.workers.dev/?token=<MAIL_TOKEN>`（令牌在 `/root/mail/config.json`，请勿公开分享；页面只读、`cache-control: no-store`）。

## 实测证据（2027-01-02）

- 配置前已备份当前规则：`wfcc@ → Outlook`、`wenfan@ → Outlook`、catch-all `drop`（`/root/mail/cf-routing-backup.json`）。
- 部署 Worker（脚本 `wfcc-mail`，handlers `email` + `fetch`，KV 绑定 `MAIL_KV`），启用 workers.dev；不带令牌访问 API 返回 401，带令牌返回 `{"ok":true,...}`。
- 规则更新为 worker 后，**真实外部邮件**到达 `wfcc@mcwfcc.win`：
  - 时间：2027-01-02 21:56:39 +0800（UTC 13:56:39），发件人 `account@mail.afdian.com`，主题含 6 位注册验证码。
  - Cloudflare Workers 分析显示 `wfcc-mail` 在 13:56:51Z 有 1 次调用，`status=success`、`errors=0`（forward 未抛异常）。
  - KV 中保存了完整 MIME；`read_mail.py --code` 成功提取 6 位验证码（此处不写具体验证码）。
- 边界/未验证项：
  - 无法登录 Outlook 验证转发落箱；但 Worker 调用 `message.forward("p123183120@outlook.com")` 未抛错且 invocation 成功，转发目标为既有已验证 destination。
  - 曾尝试本地 MX/25 端口验证目的地址作为备选；CF 验证链接需要 Dashboard 登录/交互验证，未完成。该临时路径已全部清理：MX/A 记录 `mx.mcwfcc.win` 已删除、临时 destination 已删除、临时 Worker `probe`/`portcheck` 已删除、本机 25 端口 sink 已停止且 UFW 25 已关闭。线上读取只用 Cloudflare Worker+KV，不开放任何入站邮件端口。
  - 当前规则快照见 `/root/mail/cf-routing-current.json`（600）：`wfcc@ → worker wfcc-mail`、`wenfan@ → forward Outlook`、catch-all `drop`。
  - KV 邮件保留 60 天；需要长期存档时用 `--save` 落盘 `.eml`。

## 维护/回滚

- 查看当前规则（不打印令牌）：
  ```bash
  TOKEN=$(cat /root/.cf-api-token)
  curl -s -H "Authorization: Bearer $TOKEN" \
    "https://api.cloudflare.com/client/v4/zones/fe485aa3dc2a7d0bc69d331fc4666fcf/email/routing/rules"
  ```
- 回滚到原转发规则（仅当需要放弃读取/验证码时）：把 `wfcc@mcwfcc.win` 规则 action 改回 `{"type":"forward","value":["p123183120@outlook.com"]}`；备份在 `/root/mail/cf-routing-backup.json`。**不要删除 `wenfan@` 规则或 catch-all。**
- 更新 Worker 代码：修改 `/root/mail/worker.js` 后按部署时的 multipart 方式（`metadata` + `worker.js`）PUT 到 `accounts/0fce916424fbee11649d83c8f175c055/workers/scripts/wfcc-mail`；令牌绑定为 `plain_text` 类型 `MAIL_TOKEN`（不要用旧式 `vars` 字段，实测不会生效）。
- 安全红线：仅用于用户本人账号验证码；不要把验证码/令牌写入仓库、handoff、公开日志或对外回复；不要开启开放中继；线上不监听 25 端口。
## 2027-01-02 晚补充（爱发电新账号）
- 新爱发电账号 `wfccpan` 使用 `wfcc@mcwfcc.win` 注册，注册验证码邮件已通过本链路读取（具体验证码不写入文档）；`/root/mail/read_mail.py --list/--code` 复核可用。
- 新账号主页 <https://ifdian.net/a/wfccpan>，密码/API token 在 `/root/wfos-admin/afdian.json`（600，不打印/不入库）；邮箱链路保持不变（Worker `wfcc-mail` + KV + 转发 Outlook）。
