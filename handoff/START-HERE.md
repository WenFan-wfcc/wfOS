# START HERE

1. 这是文凡 OS（wfOS）x64：一个自带引导、内核、WFS 文件系统、图形桌面与 Win32/Win64 兼容层的 64 位操作系统。
2. 全部用 Rust（内核/用户态，nightly `build-std`）与 NASM 汇编编写，桌面为帧缓冲自绘。
3. 当前基线版本：文凡 OS 2.1.2 开发线（GitHub main `cc12613`，日期 2027-01-01）。
4. 代码在 `src/`，可发布镜像与源码包在 `dist/`，全部规范/踩坑文档在 `docs/`，证据帧在 `evidence/`。
5. 看到桌面的最快命令（在已解压的 handoff 目录执行；QEMU 不在 PATH 时先读 `04-BUILD.md` 的宿主环境）：

```bash
bash tests/run_qemu_seabios.sh
```

脚本启动 QEMU SeaBIOS 加载 `dist/wfos-x64.iso`，在 `tests/out/` 留下串口日志与截图；看到“开始”任务栏和桌面图标即成功。

## 最快三步

```bash
unzip handoff-2.1.2-20270101.zip -d wfos-handoff && cd wfos-handoff
bash check.sh                 # 检查能否构建、能否运行、镜像与发布件是否同版
bash tests/run_qemu_seabios.sh  # 2 分钟内进桌面并截图
```

## 接下来做什么

按 `06-NEXT.md` 第一条开始。所有路径相对本目录；宿主绝对路径只集中写在 `04-BUILD.md` 的“宿主环境”。

规则必读：`05-RULES.md`。状态与真实数字以 `02-STATUS.md` 为准。凭据需求见 `07-CREDENTIALS.md`（不含真实值）。
