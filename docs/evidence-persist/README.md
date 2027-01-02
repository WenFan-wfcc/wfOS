# 配置盘持久化（鼠标/滚轮/Ctrl 涟漪）实测

日期：2027-01-02。环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`，2560×1600。最终 ISO sha256 `b3a5141c63c426842788c711121b2b63aa5783286df1f45d6992a1f08c796ea3`（2,764,800 B）。

## 做了什么

- 新增 `kernel/src/persist.rs`：在 ATA/AHCI 主盘 LBA 0 写一个 `WFCFG001` 配置扇区（版本、速度档、自然滚动、行数、涟漪、FNV 校验），启动时读取并恢复设置。
- 只对**已带 WFCFG 魔数**的盘或**全零的小盘（≤4096 扇区 / 2MB）**启用，避免误改任意有数据的大硬盘。
- 鼠标/滚轮/涟漪的每个设置变更都会立即保存；页内提示改为“检测到配置盘，重启后保留”/“未检测到配置盘，重启后恢复默认”。
- 测试用 1MB 空白配置盘：`qemu-system-x86_64 ... -cdrom wfos-x64.iso -boot d -drive file=cfg.img,format=raw,if=ide,index=0,media=disk ...`。

## 实测

| 证据 | 结果 |
| --- | --- |
| 首次挂空白 1MB 配置盘启动 | 串口 `[disk] kind=ide lba48=1 sectors=2048`、`[cfg] blank config disk ready`；因检测到磁盘，启动先进入安装位置页，按 `2` 试用（不写系统盘）后进欢迎页/桌面 |
| 设置页改为 1.25×、传统滚动、4 行、涟漪关 | `after-save-settings.png`；串口连续 `[cfg] saved ...` 与 `[mouse] ...` 日志 |
| 重启同一配置盘 | 串口 `[cfg] loaded speed=1.25× natural=0 lines=4 ripple=0`；`after-reboot-settings.png` 显示同样设置，提示变为“检测到配置盘，重启后保留”；`[wfa] 3 PASS / 0 FAIL` |
| 日志 | `serial-persist.log`（首轮保存/加载）、`serial-reboot.log`（最终构建重启加载） |

`after-save-settings.png` 采集于提示文案更新前的同源构建（数值与保存逻辑一致）；`after-reboot-settings.png` 为最终构建、重启加载后的页面。

## 边界 / 未做

- 目前只持久化鼠标/滚轮/涟漪四项设置；壁纸、窗口布局、已安装 WFA、账号、桌面图标位置等尚未持久化。
- 配置盘是实验性裸扇区，不是 WFS 写支持；没有日志/原子提交/双份备份，写坏即丢配置。
- 有数据盘时安装程序会把它当安装候选；配置盘目前要按 `2` 试用进入桌面（演示/测试路径）。正式版应把配置放进 WFS，并让安装器区分系统盘/数据盘/配置盘。
- `ata::probe(true)` 只探测主盘；从盘配置盘未支持；NVMe 未验证。
- 配置扇区未签名、未加密；不是安全存储，也不参与“只认主人签名”的信任链。
