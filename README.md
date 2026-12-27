# wfOS x64

一个从引导扇区写到桌面的 64 位操作系统。自带文件系统、图形桌面和 Windows 程序兼容层。

![wfOS x64 桌面](https://aka.doubaocdn.com/s/9RboNHpI7H)

## 能做什么

- **插盘即开**：镜像写入光盘或 U 盘，开机自启，几十秒进桌面；不安装、不分区、不改动原有系统
- **自己的文件系统**：自研 WFS1，从超级块到目录项全部自己定义，读写在内核里完成
- **能跑 Windows 程序**：自带兼容层，真实的 Win32 与 Win64 可执行文件可直接加载运行，导入表、重定位、系统调用逐项实现
- **完整桌面**：自适应分辨率、窗口、任务栏、开始按钮、系统信息、关于页，图形全部自己画
- **中文原生**：四千余汉字字形内嵌在内核里，界面与控制台全中文
- **极小**：内核约 200 KB，整盘镜像 1.5 MB
- **干净**：不联网、不上传、不写硬盘，跑在内存里，关机即消失
- **用户态隔离**：应用跑在最低权限环，出错只影响自己

## 运行

1. 下载 `wfos-x64.iso`
2. 写入光盘/U 盘，或直接在虚拟机（VMware / VirtualBox / QEMU）里挂载启动
3. 传统 BIOS 引导；UEFI 原生引导在路线图里

## 目录

```
boot/    引导（MBR + stage2，直接进长模式）
kernel/  内核（长模式、分页、WFS、控制台、桌面、系统调用、PE 兼容层）
user/    用户态：libsys 系统调用库、hello 示例、pehost 兼容层宿主
tools/   镜像/文件系统/PE/WFX 打包与测试脚本
demo/    PE 演示程序源码
targets/ 编译目标描述
build.sh 一键构建
```

## 构建

需要 rustc nightly、nasm、python3、qemu（可选）。

```bash
bash build.sh
python3 tools/run64.py build/out/wfos-x64.iso shot.png 10
```

字形表 `kernel/src/font.rs` 由 `tools/genfont64.py` 从系统字体生成（约 640 KB），不纳入版本库。

## 许可

见 [LICENSE](LICENSE)。著作权 WenFan_wfcc (c) 2026

---

本系统采用 Rust 语言全量编写，原生支持。
