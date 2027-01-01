# wfOS HTTPS 攻坚进展

本轮在 x64 内核里实现了真正的 TLS 1.2 客户端（不是明文假装 HTTPS）。

## 已完成（启动自检全部 PASS）

- `kernel/src/crypto.rs` — SHA-256、HMAC、TLS PRF、AES-128（S 盒运行时生成）、AES-GCM、X25519
- `kernel/src/rsa.rs` — 蒙哥马利模幂 + RSA PKCS#1 v1.5 验签
- `kernel/src/tls.rs` — DER/X.509 解析、SAN 校验、证书链验签、记录层加解密
- `kernel/src/tlsclient.rs` — 完整握手：ClientHello → ServerHello → Certificate → ServerKeyExchange（ECDHE-RSA 验签）→ ClientKeyExchange → ChangeCipherSpec → Finished 双向校验 → 应用数据
- `kernel/src/net.rs` — 新增可复用 TCP 流接口 `tcp_open / tcp_send / tcp_recv`
- `kernel/src/cloud.rs` — 更新清单默认走 443（TLS），失败回退 80

## 约束与说明

- 只支持 RSA 证书链（ECDHE-RSA + AES-128-GCM-SHA256）；若站点仅提供 ECDSA 证书需再补 ECDSA 验签
- 内置根证书：DigiCert Global Root G2、GlobalSign Root CA、ISRG Root X1

## 后续

- 端到端联调需真实网络；下一步补 ECDSA 证书链与会话复用
