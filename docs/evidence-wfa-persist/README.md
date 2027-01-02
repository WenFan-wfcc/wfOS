# WFA 包体持久化与商店安装闭环（2027-01-02）

最终 ISO：sha256 `f6f60cf4b13f05cd5e6dcc7bfa86366d1328590c3f1e5eb1c991504322dcab09`（2,787,328 B，kernel.bin 565,136 B）。
环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`，IDE 1 MB 配置盘 `cfg_wfa2.img` + e1000，2560×1600。

## 做了什么

- `kernel/src/persist.rs` 新增 WFA 包体持久化区（与配置扇区独立）：
  - 配置盘 **LBA 16 起 5 个槽位**，每槽 128 扇区（64 KB）：LBA0 为头部扇区，LBA1.. 为包体原文。
  - 头部：`WFPK0001` 魔数、版本、长度、id、显示名、原文件名、包体 SHA-256（`sha256-in-header`）。
  - `pkg_save(id,name,fname,data)`：同 id 覆盖原槽，否则用空槽；写头部 + 数据后**逐扇区回读校验**；日志 `[pkg] saved slot=0 len=3248 verify=1 name=文凡聊天`。
  - `pkg_load_named(fname, out)`：按原文件名在槽位中查找，读回后校验 SHA-256；日志 `[wfa] package restored from config disk slot=0 len=3248 name=文凡聊天-1.0.0.wfa`。
  - `pkg_erase(id)`：卸载时清零头部（数据区保留但不可加载）；日志 `[pkg] erased slot=0 id=wfc.chat`。
  - `pkg_count()`：启动时输出 `[pkg] stored=N`。
  - 仅当配置盘容量 ≥ 656 扇区（336 KB）时启用；1 MB 配置盘满足。
- `kernel/src/wfa.rs`：
  - `open_pkg(name)` 记录原文件名 `PKGFILE` 与包体长度 `PKGLEN`。
  - `read_file()` 先在 ramdisk 找；找不到时调用 `persist::pkg_load_named()` 从配置盘恢复，**恢复后的包仍走 `parse()` 的 owner 验签与内部 SHA-256 校验**。
  - 安装/修复成功（`register()` 后）调用 `persist::pkg_save()` 再 `persist::save()`；卸载时 `persist::pkg_erase()` 后 `persist::save()`。
  - 修复一个向导小 bug：`S_LOC` 的“安装”按钮不再把“修复”模式（MODE=2）覆盖成升级，修复完成页现在正确显示“修复完成”。
- `build.sh`：新增 `WFOS_NO_CHAT_PKG=1`（仅测试用）可不把聊天 WFA 放进 ramdisk，用来验证“ramdisk 无包体 → 从配置盘恢复”的路径；正式构建仍包含包体。
- `main.rs`：`persist::load()` 后打印 `[pkg] stored=N`。
- 配置扇区格式仍是 v3（注册表不变）；包体区是独立区域，不改变 v1/v2/v3 兼容性。

## 实测（最终 ISO 上重跑全流程）

### 1) 空盘 → 商店安装 → 写盘

- 空 1 MB 配置盘启动，完成首次设置（`[cfg] saved setup=1 … wfa=0`），`[pkg] stored=0`。
- 商店 → 文凡聊天（此时状态“已支持”）→ 五页安装向导（第 1 页显示“主人发布签名有效”）→ 安装完成。
- 串口：`[pkg] saved slot=0 len=3248 verify=1 name=文凡聊天`、`[cfg] saved setup=1 wp=0 names=0 mac=0 user=wfos wfa=1`。
- 截图：`01-store-before.png`、`02-wizard-welcome.png`、`03-wizard-perm.png`、`04-wizard-location.png`、`05-wizard-done.png`（“安装完成”）。
- 直接检查 `cfg_wfa2.img`：LBA0=`WFCFG001` v3、`wfa_count=1`；LBA16 头部=`WFPK0001`，`len=3248 id=wfc.chat name=文凡聊天 fname=文凡聊天-1.0.0.wfa`；详见 `disk-inspection.txt`。

### 2) 重启同盘

- 串口：`[cfg] v3 loaded setup=1 wp=0 names=0 mac=0 wfa=1 user=wfos`、`[pkg] stored=1`、`[wfa] 3 PASS / 0 FAIL`。
- 桌面出现“文凡聊天”图标（`06-desktop-installed.png`）；商店显示“已安装”（`07-store-installed-after-reboot.png`）；点击条目打开升级/修复/卸载页（`08-wizard-choose.png`）。

### 3) ramdisk 无包体 → 从配置盘恢复 → 修复

- 用 `WFOS_NO_CHAT_PKG=1` 构建的测试 ISO（`build-test/wfos-nopkg.iso`，ramdisk 不含聊天 WFA）启动同一配置盘。
- 串口：`[cfg] v3 loaded … wfa=1`、`[pkg] stored=1`；点击商店条目的瞬间输出：
  `[wfa] package restored from config disk slot=0 len=3248 name=文凡聊天-1.0.0.wfa`
- 向导正常打开（`09-persisted-body-wizard.png`）；选择“修复”→ 下一页 → 安装，串口：
  `[pkg] saved slot=0 len=3248 verify=1 name=文凡聊天`、`[cfg] saved … wfa=1`；完成页显示“修复完成”（`11-repair-done.png`）。
- 说明：恢复的包体通过了 owner 签名验证与 SHA-256 校验，且能完整重走解包/安装流程。

### 4) 卸载 → 擦除包体

- 在已安装盘上：商店 → 文凡聊天 → 卸载 → 确认页（`12-uninstall-confirm.png`）→ 确认卸载。
- 串口：`[pkg] erased slot=0 id=wfc.chat`、`[cfg] saved … wfa=0`；卸载完成页 `13-uninstalled.png`。
- 直接检查 `cfg_wfa2_unins.img`：LBA16 头部魔数已清零、`wfa_count=0`（`disk-inspection.txt`）。

### 5) 回归

- UEFI/OVMF 签名启动：`[uefi] image signature OK owner=1 kernel_sha256=c9df8ae4…`、`[boot] uefi_verified=1`、`[wfa] 3 PASS`、`[drv] builtin=6 planned=4 owner_sig=1`。
- BIOS 最终镜像加载已安装配置盘：`[cfg] v3 loaded … wfa=1`、`[pkg] stored=1`、`[wfa] 3 PASS`。
- 日志：`serial-install.log`、`serial-reboot.log`、`serial-nopkg-iso.log`、`serial-uninstall.log`。

## 边界 / 未完成

- 包体持久化是**配置盘上的固定槽位**（5 槽 × 约 63.5 KB），不是文件系统；不支持目录、变长分配、压缩、去重；超过 65,024 B 的 WFA 拒绝保存。
- 仅 `wfa.rs` 安装向导安装的包会写盘；商店仍不下载 WFA，官网软件（微信/QQ/WPS/钉钉/抖音）仍未适配运行。
- 无原子写/事务/双备份：先写头部再写数据；断电可能造成头部哈希不匹配，此时回退加载失败（不会执行坏包，但包体丢失）；无回滚保护。
- `pkg_erase` 只清零头部，不擦除数据区（不是安全擦除）。
- 头部的 SHA-256 只做完整性；安全仍依赖 WFA 内 owner 签名；没有加密、没有每包权限隔离。
- 只实测文凡聊天一个包；WFA 安装仍是“登记 + 保存包体 + 内置模块”，没有真正把 payload 文件写到用户文件系统；`WFOS_NO_CHAT_PKG` 只是测试开关。
- 未测篡改持久化包体的拒绝路径（设计上头部 SHA-256 与 owner 验签都会拦截）；未测 5 个槽位全满、覆盖已有包、电源掉电恢复。
