# wfOS x64 · 苹果模式、教学应用与兼容层

## 设置左侧导航图标
11 项导航各配一枚 16px 自绘图标（显示器、蓝牙、网络弧、调色板、四格、账户、时钟、手柄、辅助、锁、更新箭头），选中态蓝色、未选灰蓝。

## 苹果模式（macOS 风格顶部菜单栏）
- 开启后桌面顶部出现 26px 菜单栏：左侧苹果标志 + 「访达」 + 文件 / 编辑 / 显示 / 前往 / 窗口 / 帮助，右侧 Wi-Fi 三点、时间、日期。
- 桌面图标整体下移 26px 让位，窗口与任务栏不受影响。
- 入口：设置 › 个性化 › 外观 › 「苹果模式（顶部菜单栏）」开关，默认关闭。

## 希沃白板（教学白板）
- 左侧工具条：笔、橡皮、清空、保存；右侧浅灰点阵画布。
- 笔迹为点序列（最多 2048 点），拖动时按段连接绘制；橡皮按 20px 半径擦点；底部实时显示笔迹数。

## 视频展台
- 深色预览区 + 右侧操作条：拍照、冻结、放大、缩小、旋转；底部显示当前缩放比例。
- 未接摄像头时显示「摄像头画面（预览）」占位。

## Windows DLL 兼容层
内置桩从 10 库 27 项扩到 **52 库 143 项**，覆盖 Win10/11 同代新增库：kernelbase、bcrypt、ncrypt、crypt32、wintrust、webauthn、d3d11、d3d12、dxgi、d2d1、dwrite、dcomp、dwmapi、shcore、windows.storage、mfplat、mfreadwrite、propsys、uxtheme、userenv、cfgmgr32、iphlpapi、secur32、sspicli、version、psapi、winhttp、wininet、dbghelp、pdh、winmm、xaudio2_9、d3dcompiler_47、opengl32、uiautomationcore 及 api-ms-win-core-* API set。

## 关于 GitHub 自动更新
- 源码与文档走仓库 `WenFan-wfcc/wfOS`，可用于检查更新（比对 main 提交号或 release tag）。
- ISO 建议走 GitHub Releases：客户端读 `releases/latest` 的 tag_name 与 assets 直链。
- 当前构建环境只能推文本文件、无法上传 release 资产，因此线上自动更新仍走自家站点 `xiazai.mcwfcc.win` 的 update.txt 清单，两条线并行。
