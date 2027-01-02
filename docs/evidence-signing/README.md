# 只认主人发布签名（WFA）实测

日期：2027-01-02。环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`，2560×1600。

最终 ISO sha256 `c53db10d9140fd84eb256a67aaeb04e0e52b885d97edfc5bb3edc7b5f80f90f9`（2,764,800 B，kernel.bin 540,744 B）。

## 做了什么

- 生成独立 owner 发布密钥（RSA-2048）：私钥在仓库外 `M:\WFOS\owner-keys\wfos-release-key.json`，公钥写入 `kernel/src/wfa_key.rs` 的 `RELEASE_N/RELEASE_E`。
- `kernel/src/wfa.rs` 验签改用 `RELEASE_N/RELEASE_E`，不再信任 `DEV_N/DEV_E`；失败文案与安装向导文案同步改为“主人发布签名”。
- `build.sh` 与 `tools/mkwwfa.py` 优先查找 owner 密钥，开发密钥仅作最后回退且不会通过生产内核。
- 旧 `tools/dev-signing-key.json` 仍保留在仓库作开发测试，但已不是系统信任根。

## 实测

| 项 | 结果 |
| --- | --- |
| 启动 final ISO（owner 私钥签 WFA） | 串口 `[wfa] 3 PASS / 0 FAIL`；安装向导首页显示“主人发布签名有效（RSA-2048 / SHA-256）” |
| `owner-signed-wfa.png` | 抓帧见安装向导首页（文凡聊天 1.0.0，绿色签名状态） |
| `serial-owner-signed.log` | 含 `[wfa] 3 PASS / 0 FAIL`，无验签失败 |
| 负向：旧开发密钥签同名聊天包，再用默认（owner 公钥）的 `mkwwfa.py verify` 校验 | 失败，退出码 1，输出“签名校验失败：包被篡改，或不是主人发布密钥签名” |

## 边界

- 目前只有 WFA 应用包走 owner 信任；内置驱动、系统镜像、商店清单尚未纳入签名链。
- 没有吊销列表、多槽位轮换、时间戳/防回滚；丢失/泄露私钥需要重编内核并发布。
- 负向测试验证的是 `mkwwfa.py` 的 owner 公钥校验；内核 `wfa.rs` 使用同一 `RELEASE_N/E` 和验签逻辑，但未单独做一个“开发签名包进内核安装向导”的端到端抓帧。
- 私钥当前在本机仓库外，已限制 ACL；生产上建议移到离线机/HSM 并做备份。
