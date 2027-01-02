# 应用商店 2.0：三层签名目录（离线可用）

日期：2027-01-02。环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`，2560×1600。

最终 ISO：`wfos-store.iso`，sha256 `b251881819db5bf77c585e9f909e8a0873a36e584896bedbef9782f38f00a807`（2,772,992 B）。

## 做了什么

- 新增 `store/catalog.txt`（`tier|名称|类别|状态|来源|说明`）：
  - `builtin` 9 个内置应用：设置、此电脑、文凡 OS、应用商店、文凡 Office、图片查看器、3D 演示、命令行、文凡安全。
  - `wfa` 1 个已支持 WFA：文凡聊天（主人签名）。
  - `official` 5 个国民级软件：微信、QQ、WPS Office、钉钉、抖音；状态统一为 **官网获取（适配中）**，来源写官方网站域名。
- `tools/sign_store_catalog.py`：构建时用 owner 私钥签目录，生成 `kernel/src/store_catalog.rs`（不入库）。
- `kernel/src/catalog.rs`：启动用 `RELEASE_N/E` 验签，串口 `[catalog] builtin=9 wfa=1 official=5 owner_sig=1`。
- 商店窗口改为签名目录视图（`store()`）：显示“主人签名目录有效”、三层分区、内置应用两列、已支持 WFA、官网软件名称/类别/状态/官方域名；底部明确“官网软件只登记官方来源；安装包适配中，不表示已能运行”。
- 旧的云端清单函数保留为 `store_legacy()`（未删除，后续可并入）；当前商店不依赖网络即可显示签名目录。

## 实测

- 串口：`[wfa] 3 PASS / 0 FAIL`、`[drv] builtin=5 planned=5 owner_sig=1`、`[catalog] builtin=9 wfa=1 official=5 owner_sig=1`。
- `store-catalog.png`：打开应用商店，显示三层目录，官网五项均标“官网获取（适配中）”；PASS。
- `serial-store.log`：对应启动串口日志。

## 未做 / 边界

- 官网安装包**尚未适配运行**：本页只是登记官方来源与适配状态，未实现下载、安装器解包、Win32/COM/DirectX 兼容、静默安装、更新；微信/QQ/WPS/钉钉/抖音当前仍不能在这版 wfOS 里运行。
- 未实现条目点击下载/详情页/云端同步；旧 `xiazai.mcwfcc.win` 清单仍存在但未并入新界面。
- 目录签名覆盖的是条目清单，不是安装包二进制；`official` 条目的 license/官网条款未逐项审核，只登记首页/下载页域名。
- 没有可选 WFA 商店安装/更新/卸载闭环；`wfa` 目前只有文凡聊天一项。
