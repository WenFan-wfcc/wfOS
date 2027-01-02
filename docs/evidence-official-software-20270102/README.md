# 国民级软件官方来源评估（2027-01-02，未适配运行）

结论：**微信/QQ/WPS/钉钉/抖音仍不支持运行**。本文件只记录从官方页面/官方下载配置获取的入口、类型、大小/时间与实测边界，不镜像安装包，不把“来源登记”写成“已适配”。

## 官方入口与元数据（2027-01-02 UTC 抓取）

| 软件 | 官方页面 | 官方下载入口（官方域） | 类型 | 大小(B) | Last-Modified | 备注 |
| --- | --- | --- | --- | ---: | --- | --- |
| 微信 | https://pc.weixin.qq.com/ | https://dldir1v6.qq.com/weixin/Windows/WeChatSetup_x86.exe | PE/安装器 | 183,836,648 | 2025-09-03 | 页面另有 WeChatWin_4.2.2.exe 262,174,896 B（2026-12-29） |
| QQ | https://im.qq.com/ | 官方配置 https://qq-web.cdn-go.cn/im.qq.com_new/latest/rainbow/pcConfig.json：新架构 NT 链接 `.../QQNTV2/9.9.36/.../QQ_9.9.36_260924_x64_01.exe`（云服务器 IP HEAD/Range 返回 403，未下载）；同配置 `downloadUrl` 旧版 https://qqdl.gtimg.cn/qqfile/qq/PCQQ/PCQQ9.7.25/QQ9.7.25.29417.exe 可访问 | PE/安装器 | 229,207,216（旧版） | 2026-05-14（旧版） | 官方配置版本 9.9.36（2026-09-24）；NT 链接 403 边界已记录 |
| WPS Office | https://www.wps.cn/ · https://ep.wps.cn/download | https://wdl1.cache.wps.cn/wps/download/ep/WPS2019/WPSPro_11.8.2.10912.exe | PE/安装器 | 295,987,968 | 2022-03-08 | 页面同时有 365/个人版下载入口（需页面 JS 触发） |
| 钉钉 | https://www.dingtalk.com/download | https://dtapp-cast.dingtalk.com/202908242023/4090273bee39319286ee77436ca0b845/dingtalk-desktop/win_installer/Release/DingTalk_v8.2.0.260119001.exe | PE/安装器 | 460,186,048 | 2026-01-19 | 官方下载页 HTML 直接给出 |
| 抖音 | https://www.douyin.com/downloadpage | https://lf-douyin-pc-web.douyinstatic.com/obj/douyin-pc-web/douyin-pc-client/7044145585217083655/releases/297730692/7.2.0/win32-ia32/douyin-downloader-v7.2.0-win32-ia32-49284030a.exe | PE32 下载器 | 4,811,104 | 2026-01-22 | 页面列出多个渠道包；另有 3.2.0 default.exe 3,119,784 B（2023-12-13） |

- 仅下载并计算了最小的抖音官方下载器（4,811,104 B）：SHA-256 `483866933bb661f15c33a6bc9115e07eba2352db91db208681f06800ac202127`；PE 解析：machine=0x14c (x86)、sections=5、PE32 magic=0x10b、subsystem=2 (GUI)。下载后已删除，不保留安装包镜像。
- 微信/QQ/WPS/钉钉安装器体积 180–460 MB，本轮只做官方 HEAD/元数据采集，未下载计算 SHA-256（持续下载会占用大量磁盘/时间；后续可按需逐个下载临时计算后删除）；不把未计算的哈希编造出来。

## 与 wfOS PE 兼容层现状对照（为何当前不能运行）
- `user/pehost/src/main.rs`：静态 `BUF: [u8; 0x20000]`（**128 KB**）读取目标 PE；仅实现 10 个导入桩（GetStdHandle/WriteFile/ExitProcess/GetTickCount/Sleep/VirtualAlloc/VirtualFree/GetModuleHandleA/LoadLibraryA/MessageBoxA），只覆盖 PE32/PE32+ 的简单控制台/MessageBox 路径；无 COM、.NET、DirectX、音视频、服务/驱动、安装器解包、注册表/文件系统写入（WFS 只读）。
- `build.sh` 的内存盘 `ramdisk.wfs` 当前约 45 KB（44 块），无法容纳上述 4.8 MB–460 MB 安装器；`pehost` 的 128 KB 缓冲也无法直接读入。
- 因此本轮**没有实际在 QEMU 中加载这些安装器/主程序**，也没有把任何一项写成“已支持/可运行”；下一步需先扩展 pehost 缓冲/分块映射/WFS 可写或临时文件、补齐安装器常见导入与 Win32 GUI/COM 基础，再逐个实测记录真实失败点。

## 边界
- 仅记录官方来源与时间；条款/许可未逐项审核；未镜像、未修改、未分发安装包。
- 现有商店目录仍为 `builtin=9 / wfa=1 / official=5`，official 项仅表示官方来源登记。
