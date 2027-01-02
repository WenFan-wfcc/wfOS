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

## 追加：WFA 入口与安装登记持久化（2027-01-02 晚）

- 商店「已支持 WFA」条目现在可点击：文凡聊天打开同一 `wfa::open_pkg` 安装/升级/修复/卸载向导；已安装时状态显示“已安装”（`wfa::is_installed("wfc.chat")`）。
- 配置盘升级 **v3**（兼容读取 v1/v2）：在 v2 基础上追加最多 5 条 WFA 安装登记（id/版本/名称，每条 76 字节，校验覆盖到 offset 464）。布局：`80` WFA 条数，`84` 起条目，`464` 校验。
- `wfa::poll()` 在登记（安装/修复完成）与 `unregister`（卸载）后调用 `persist::save()`；启动时 `restore_reg()` 恢复登记，并同步 `chat::set_pkg(true)`。
- 实测：
  - 合成 v3 配置盘（含 `wfc.chat 1.0.0 文凡聊天`）启动：串口 `[cfg] v3 loaded setup=1 wp=2 names=1 mac=0 wfa=1 user=wfos`；`wfa-installed-desktop.png` 显示桌面文凡聊天图标；`store-wfa-installed.png` 显示“已安装”；点击条目打开 `store-wfa-open.png` 的升级/修复/卸载选择页。
  - 在该页点卸载并确认：卸载进度到完成后串口 `[cfg] saved setup=1 wp=2 names=1 mac=0 user=wfos wfa=0`（保存链路 PASS）。
  - 日志 `serial-wfa-registry.log`。
- 边界：WFA 包体仍在 ramdisk，持久化的是安装登记而非外部安装包文件；尚未做“未安装状态下从商店点击→完整安装→重启”的单条端到端抓帧；商店只接入了文凡聊天这一个 WFA 入口；商店不下载/更新 WFA；配置 v3 最多持久化 5 条登记（内存登记上限 8）。

> 后续更新（2027-01-02）：WFA 包体已持久化到配置盘 LBA16 起的 5 个槽位，并已实测“空盘商店安装 → 重启 → 已安装 → 无包体 ISO 从磁盘恢复并修复 → 卸载擦除”的完整链路；见 `docs/evidence-wfa-persist/`。商店仍只接入文凡聊天，仍不下载/更新 WFA，官网软件仍未适配运行。
- 新 ISO sha256 `3dc72e41540f1a4918ce727a067db6d97dc5d153ba21c1ed2256a01f91b805f0`（2,775,040 B）。
