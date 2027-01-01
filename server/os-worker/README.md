# os.mcwfcc.win Worker（文凡 OS 云端后台）

源码：[worker.mjs](worker.mjs)。线上脚本名 `os`，路由 `os.mcwfcc.win/* -> os`。

## 绑定

| 绑定 | 类型 | 目标 | 用途 |
| --- | --- | --- | --- |
| `CODES` | KV | `wfos-codes` (`4153094e08e248d7b4fd2d9a82fbf42d`) | 激活码、管理员会话 `sess:*` |
| `KV` | KV | `PAN_KV` (`121757ad9585426ba36dd39d883db8aa`) | 开发者账号 `os:dev:*`、开发者会话 `os:devsess:*`、邮件线索 `os:lead:*` |
| `DOWNLOADS` | R2 | `xiazai-downloads` | 测试版镜像，键 `wfos/wfos-test.iso` |
| `ADMIN_USER` / `ADMIN_KEY` | 文本 | 线上已有 | 管理员账号口令；只在 Cloudflare 绑定里，不进仓库 |

## 页面与接口

| 路径 | 说明 |
| --- | --- |
| `/` | 首页（公开） |
| `/login` | 管理员登录 |
| `/admin` | 管理后台；未登录 302 到 `/login?next=/admin`。含激活码、开发者审批/停用/删除、邮件线索 |
| `/register` | 开发者申请注册（邮箱 + 昵称 + 口令）→ 生成开发者 ID，状态 `pending` |
| `/developer/login` | 开发者登录，设置 HttpOnly + Secure + SameSite=Lax 的 `devsess` 会话 cookie |
| `/beta` | 测试版下载页；未登录 / 未注册 / 待审批 / 已停用一律 403 |
| `/beta/download` | 仅 active 开发者可下载 R2 中的测试版 ISO |
| `POST /api/dev/register` | 注册开发者 |
| `POST /api/dev/login` / `/api/dev/logout` / `GET /api/dev/me` | 开发者会话 |
| `POST /api/dev/lead` | wfOS 内「开发者计划」邮箱上报 |
| `GET /api/trial?dev=WFD-...` | wfOS 试用校验；仅 active 开发者返回 `ok:true`，否则 403 |
| `GET /api/beta/check?dev=WFD-...` | wfOS 测试版权限校验 |
| `POST /api/admin/dev/action` | 管理员对开发者执行 `approve` / `disable` / `delete` |
| `GET /api/admin/devs` / `/api/admin/leads` | 管理员列表 |
| `/api/gen` `/api/list` `/api/activate` | 原有激活码接口（保留） |

激活码三种模式 `perm` / `days` / `uses` 互斥：生成时只采用当前 `mode` 对应的参数，不会同时接受天数和次数。

开发者口令用 PBKDF2-SHA256（100,000 次迭代、随机 16 字节盐）存储；会话 cookie 为 HttpOnly、Secure、SameSite=Lax。

## 部署

```powershell
$env:CF_API_TOKEN = '<Cloudflare API Token>'
$env:CF_ACCOUNT_ID = '0fce916424fbee11649d83c8f175c055'
node tools/deploy_os_worker.mjs
```

部署脚本只走 Cloudflare v4 API：读取现有绑定（保留管理员口令），上传新脚本并绑定 `CODES` / `KV` / `DOWNLOADS`。令牌不会写入任何文件。
