# wfOS x64

一个从引导扇区写到桌面的 64 位操作系统。自带文件系统、图形桌面、Windows 程序兼容层，以及自研浏览器内核。

![wfOS x64 桌面](https://aka.doubaocdn.com/s/G3EwSrbM9a)

## 能做什么

- **插盘即开**：镜像写入光盘或 U 盘，开机自启，几十秒进桌面；不安装、不分区、不改动原有系统
- **自己的文件系统**：自研 WFS1，从超级块到目录项全部自己定义，读写在内核里完成
- **能跑 Windows 程序**：自带兼容层，真实的 Win32 与 Win64 可执行文件可直接加载运行，导入表、重定位、系统调用逐项实现
- **全分辨率自适应**：720p 到 4K 全部主流分辨率，界面按屏幕尺寸自动缩放，显示器不用挑
- **完整桌面体验**：自绘图标、窗口、任务栏、开始界面、任务管理器、回收站，图形全部自己画
- **自研浏览器内核 WFO**：自己解析标签、自己排版、自己绘制，不依赖任何现成引擎
- **网卡识别**：内置 PCI 网卡枚举、e1000 驱动与 DHCP 客户端，插上常见的有线网卡即可被系统识别
- **中文原生**：四千余汉字字形内嵌在内核里，界面与控制台全中文
- **极小**：内核约 220 KB，整盘镜像 1.5 MB
- **干净**：不安装、不写硬盘，跑在内存里，关机即消失
- **用户态隔离**：应用跑在最低权限环，出错只影响自己

## 运行

**方式一：直接构建（推荐）**

```bash
bash build.sh                      # 产出 build/out/wfos-x64.iso
python3 tools/run64.py build/out/wfos-x64.iso shot.png 10   # 无头跑一遍并截图
```

**方式二：用现成镜像**

- 镜像下载：[wfos-x64.iso](https://aka.doubaocdn.com/s/Zl6SYftc4s)
- 源码包下载：[wfOS-x64-src.tar.gz](https://aka.doubaocdn.com/s/UFzEghsZYA)

把 `wfos-x64.iso` 写入光盘/U 盘，或直接在虚拟机（VMware / VirtualBox / QEMU）里挂载启动。VMware 新建虚拟机时客户机选「其他 / 其他 32 位」，固件用 BIOS，关闭 3D 加速，再挂载 ISO。

传统 BIOS 引导；UEFI 原生引导在路线图里。

## 目录

```
boot/    引导（MBR + stage2，直接进长模式）
kernel/  内核（长模式、分页、WFS、控制台、桌面、浏览器内核、网络、系统调用、PE 兼容层）
user/    用户态：libsys 系统调用库、hello 示例、pehost 兼容层宿主
tools/   镜像/文件系统/PE/WFX 打包与测试脚本
demo/    PE 演示程序源码
targets/ 编译目标描述
build.sh 一键构建
```

## 构建

需要 rustc nightly、nasm、python3、qemu（可选）。首次构建若缺 `kernel/src/font.rs`，会自动调 `tools/genfont64.py` 从系统字体生成字形表（约 640 KB，需文泉驿与 DejaVu 字体），随后与 `kernel/src/font_tail.rs` 拼成完整字库模块。

```bash
bash build.sh
```

## 许可

见 [LICENSE](LICENSE)。著作权 WenFan_wfcc (c) 2026

---

本系统采用 Rust 语言全量编写，原生支持。
