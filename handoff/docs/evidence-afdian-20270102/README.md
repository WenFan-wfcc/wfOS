# 爱发电新账号 wfccpan 证据（2027-01-02）

- 账号：云端邮箱 `wfcc@mcwfcc.win` 注册成功；主页 `https://ifdian.net/a/wfccpan`（备用 `https://afdian.com/a/wfccpan`），旧 `WenFan_wfcc` 保留备用。密码/API token 在 `/root/wfos-admin/afdian.json`（600，不打印/不入库）。
- 已通过站方 API 完善（登录使用站方前端同款 AES-CBC+RSA 请求加密；session 存 `/root/wfos-admin/afdian-session.json` 600）：
  - 创作者资料：名称 `文凡 OS（wfOS）`、头像/封面已上传（afdiancdn）、`url_slug=wfccpan`、分类「技术」、简介含 GitHub/下载站/B站链接。
  - 档位（`/api/creator/all-plans` 确认 4 个）：¥6.66/月、¥15/月、¥36/月（服务器支持）、¥100/年；自选金额说明已启用。
  - 动态：发布 1 条免费动态「文凡 OS 2.2 开发线进展与支持入口」（含 B 站/GitHub/下载站/爱发电入口及未认证说明）。
  - 开放 API：创建并保存 token 到 afdian.json（600）；`query-order` 实测 ec=200，订单数 0。
- B 站主页：`https://space.bilibili.com/3546867283528001`（已挂到创作者简介/动态/pay 页/下载站）。
- 如实边界：`/api/my/profile` 显示 `is_verified=0`，平台展示名带 `[未认证]`；**实名认证与收款方式未填写，必须用户本人完成**；当前无真实订单/无收入，不虚报。未改动旧 `WenFan_wfcc` 账号。
