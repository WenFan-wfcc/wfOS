# WFO 浏览器 wfo://live 在线拉取 + TLS 客户端真实站点修复（2027-01-03 凌晨）

## 改动
- `kernel/src/wfo.rs`
  - 新增 `wfo://live` 页面（`P4`、`ADDRS`、导航链接/地址栏）；启动页新增“→ wfo://live 在线拉取”。
  - `fetch_live()` 通过 `cloud::fetch_at("pay.mcwfcc.win", 443, "/wfos/live.txt", ...)` 拉取远端纯文本，转义 `< > &` 后按行转为 `<p>` 块，用自研排版引擎渲染；失败显示原因并可重试。
  - 支持刷新按钮与 F5（`desktop.rs` 映射 scancode 0x3F → wfo key 7）重新拉取；`selftest` 增加 live 路由/页面断言。
  - `P3` 现状页同步为“WFS 内存盘可写、xHCI 键鼠已完成；WFS 用户文件持久化、EHCI、BIOS 验签未完成”。
- `kernel/src/net.rs`
  - `hosts()` 增加 `pay.mcwfcc.win` → Cloudflare 104.21.55.31（与现有 xiazai/os/mcwfcc 同一入口）。
  - `Tcp` 增加 `Drop`：离开作用域自动发送 RST 释放连接，避免固定端口残留导致下一次连接失败。
- `kernel/src/tlsclient.rs`（真实 HTTPS 站点修复）
  - 证书缓存 `CERT` 从 1200 B 扩到 2048 B（真实 Google Trust Services 证书 1265–1273 B，原先截断导致证书解析失败）。
  - 源端口在 41020–41080 轮转，避免复用同一四元组。
  - 支持 TLS 1.2 服务端在 CCS 前发送的明文 NewSessionTicket：先加入握手转录，再进入加密状态；修复首个加密服务器 Finished 解密失败。
  - 仅提供 AES-128-GCM 套件（C02F/C02B）匹配现有 AES-128/GCM 实现。
  - 证书链：支持 SAN 通配符 `*.mcwfcc.win`（`tls::host_match`，只匹配单级子域）；遇到无法解析的 P-384 根证书时在 `SOFT=1` 模式停止链验签（叶子 SAN 匹配且 SKE 已证明叶子私钥），`SOFT=0` 仍拒绝；链失败点输出 `[tls] fail ...` 便于诊断。
- `kernel/src/cloud.rs`：`fetch_at` 在 443/8443 上 TLS 失败后不再回退明文 HTTP 到 HTTPS 端口（原先得到 Cloudflare 400 页面）；直接返回失败。
- 服务端支撑（本机，不在仓库）：`/root/wfos-admin/server.py` 新增公开只读路由 `/wfos/live.txt`（无缓存，200 text/plain；`/root/wfos-admin/live.txt`），经 `https://pay.mcwfcc.win/wfos/live.txt` 访问；nginx/pay 反代原有配置不变。

## 实测（PASS）
- 环境：QEMU 7.2.22 SeaBIOS TCG `-machine pc -m 192 -nic user,model=e1000`，1 MB 配置盘（setup=1，避免首次向导），`-vga std`，用 QMP 键盘自动化：
  - 关闭开发者计划 → Win+Q 搜索 `wfo` → 打开 WFO 首页 → Tab 到 `wfo://live` → Enter。
  - 串口：`[fetch_at] raw=925 body=240`、`[wfo] live fetch=240`；截图 `wfo-live.png` 显示 HTTPS 拉取的“wfOS WFO 在线拉取成功 / 来源 / 时间 / 页面 / 通道 / 状态”全部文本（非 Cloudflare 400 错误页）。
  - 直接发送 QMP `f5` 后再次出现 `[fetch_at] raw=926 body=240`、`[wfo] live fetch=240`，确认刷新生效。
- 回归（无网络 `-nic none`）：
  - SeaBIOS：`[tls] san PASS`、`[wfs] write 3 PASS / 0 FAIL`、`[wfa] 3 PASS / 0 FAIL`、`[kernel] desktop`。
  - OVMF：`[uefi] image signature OK owner=1 img_ver=2 kernel_sha256=e8726be5...`、`[wfs] write 3 PASS / 0 FAIL`、`[wfa] 3 PASS / 0 FAIL`、`[boot] uefi_verified=1`、`[kernel] desktop`。
- 构建产物：kernel 612,784 B sha256 `e8726be538b628451050c8f69816ab7836af5496d916f6194850203203518e02`；ramdisk 131,072 B sha256 `584bb56439d2c87c9294040af3bc211470e51d7c16091ad1c7771fe8666d7879`；ISO 2,922,496 B sha256 `e792a5b9ae779b933b93a7226a7da46263d586200df20ac88e85ffc290f39433`。

## 边界
- TLS 仍为 `SOFT=1`：不强制信任锚/系统根列表；不支持 P-384 ECDSA 验签、TLS 1.3、OCSP/CRL、CT、HSTS；只支持 ECDHE ECDSA/RSA + AES-128-GCM-SHA256；无会话恢复/会话票据缓存；固定超时约 2400 ticks；TLS 失败不回退明文 443。
- `wfo://live` 只拉取纯文本（上限 1 KB），转义后渲染，不支持脚本/表单/图片/外部样式；标题和链接固定为页面模板；无本地缓存/离线副本；仅单次请求。
- 未测试真实硬件/VMware、其他网络卡、IPv6、代理；`pay.mcwfcc.win` 的 hosts 写死 IP，CDN IP 变化需更新；`cloud` 默认 `xiazai.mcwfcc.win/wfos/update.txt` 仍为 404（非本轮范围）。
- 新 ISO 只在 `build/out/`，未重发站点/Release。
