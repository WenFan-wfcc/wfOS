# wfOS x64

一个从引导扇区写到桌面的 64 位操作系统。自带文件系统、图形桌面和 Windows 程序兼容层。

![wfOS x64 桌面](https://aka.doubaocdn.com/s/AanwvA4n5l)

## 能做什么

- **插盘即开**：镜像写入光盘或 U 盘，开机自启，几十秒进桌面；不安装、不分区、不改动原有系统
- **自己的文件系统**：自研 WFS1，从超级块到目录项全部自己定义，读写在内核里完成
- **能跑 Windows 程序**：自带兼容层，真实的 Win32 与 Win64 可执行文件可直接加载运行，导入表、重定位、系统调用逐项实现
- **完整桌面**：图标可拖动、窗口可拖动、任务栏可拖动排序，鼠标点击即开，开始界面为整页应用页
- **应用商店**：内置应用商店，扫描自研文件系统里的应用并列出，可直接运行
- **自适应分辨率**：720p 到 4K 主流分辨率全部支持，界面按屏宽自动缩放
- **中文原生**：四千余汉字字形内嵌在内核里，界面与控制台全中文
- **极小**：内核约 190 KB，整盘镜像 1.5 MB
- **干净**：不联网、不上传、不写硬盘，跑在内存里，关机即消失
- **用户态隔离**：应用跑在最低权限环，出错只影响自己

## 界面

| 用户协议（首版） | 桌面 | 应用商店 |
| --- | --- | --- |
| ![](https://aka.doubaocdn.com/s/ffm2Osx21N) | ![](https://aka.doubaocdn.com/s/hhdIRXysMh) | ![](https://aka.doubaocdn.com/s/E0XRPwA2bT) |

拖动图标、拖动窗口、拖动任务栏按钮实时生效：

![](https://aka.doubaocdn.com/s/qVAKmxRsMf)

## 下载

| 文件 | 说明 |
| --- | --- |
| [wfos-x64.iso](https://aka.doubaocdn.com/s/MTy3zNqD6n) | 启动镜像，1.5 MB |
| [wfOS-x64-src.tar.gz](https://aka.doubaocdn.com/s/9zv7VX5v8i) | 完整源码 |

## 运行

**方式一：直接构建（推荐）**

```bash
bash build.sh                      # 产出 build/out/wfos-x64.iso
python3 tools/run64.py build/out/wfos-x64.iso shot.png 10   # 无头跑一遍并截图
```

**方式二：用现成镜像**

把 `wfos-x64.iso` 写入光盘/U 盘，或直接在虚拟机（VMware / VirtualBox / QEMU）里挂载启动。

传统 BIOS 引导；UEFI 原生引导在路线图里。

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

需要 rustc nightly、nasm、python3、qemu（可选）。首次构建若缺 `kernel/src/font.rs`，会自动调 `tools/genfont64.py` 从系统字体生成字形表（约 640 KB，需文泉驿与 DejaVu 字体），随后与 `kernel/src/font_tail.rs` 拼成完整字库模块。

```bash
bash build.sh
```

## 许可与协议

- 许可协议：[MIT-NC](LICENSE)：以 MIT 为基础，禁止任何商业使用，禁止 Anthropic 的所有使用（含 Claude 全系列）
- 用户协议：[EULA v1](EULA.md)：当前为非正式版，可能存在隐性缺陷，正式版发布后修订
- 协议全文历史：[wfOS-EULA](https://github.com/WenFan-wfcc/wfOS-EULA)

著作权 WenFan_wfcc (c) 2026

---

本系统采用 Rust 语言全量编写，原生支持。
