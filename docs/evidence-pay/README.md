# 创收闭环 pay.mcwfcc.win 证据（2027-01-02）

- 已上线：`https://pay.mcwfcc.win/`（DNS A → 64.176.222.138 代理；CF ruleset `wfos-http` 追加 pay ssl flexible，保留 xiazai/ht 规则；nginx 新增 pay.server 块，保留默认站/ht；强制 HTTPS 跳转）。
- 功能：公开支持页/商品/下单（蜜罐+每日 HMAC 表单 token+IP 限流 5 单/10 分钟）；订单号 `YYYYMMDD-XXXXXX` + 私密 token 状态页；后台 `/orders`（确认收款并完成/自动发网盘兑换码/取消/备注/月度真实收入进度）；后台 `/payment`（付款说明文本、微信/支付宝收款码上传/替换/删除，PNG/JPG ≤1.5MB）；`/pay-qr/{wechat,alipay}`；下载站首页加入支持入口。
- 本地端到端测试（临时配置 `/tmp/paytest/config.json`，端口 18099，未污染生产订单）：公开页 200/待上传、坏 token 400、蜜罐 400、下单 302+状态页 200、错 token 404、后台登录、CSRF 拒绝 400、备注 200、取消 200、网盘订单确认生成 8 位兑换码并在状态页显示、付款说明保存、PNG 上传/读取/非法文件拒绝/删除 404 —— 全部通过。
- 测试兑换码已用 CF API 从 PAN_KV（namespace 121757ad9585426ba36dd39d883db8aa，key `code:<CODE>`）删除成功；生产订单目录为空。
- 公网验收：`https://pay.mcwfcc.win/` 200（含 待站长上传、¥0.00 真实进度）、`https://ht.mcwfcc.win/login` 200、下载站 200 且含 pay 入口、`http://pay.mcwfcc.win/` 301 到 HTTPS。
- 边界：**用户收款码尚未上传**，页面显示“待站长上传”，当前**无真实订单/无收入**，目标 ¥36/月只是目标；生产后台需用户登录上传收款码后即可开卖。管理员口令未在测试中修改。
