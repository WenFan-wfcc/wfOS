# WFO 自研浏览器内核维护 证据（2027-01-02 晚）

## 环境与构建
- QEMU 7.2.22 / SeaBIOS TCG，`-m 160 -nic none -vga std -gdb 1235 -qmp 4470`；构建 `WFOS_SIGNING_KEY=... bash build.sh`。
- 产物：kernel.bin 597,336 B（sha256 `6052ff1223f4958343c5a0cd8b15e3cd28ea6e7c23a91c1770a93163794cf45b`），ISO 2,820,096 B（sha256 `01ed80e00881807fc0f05a47663af48565a035e2aa276e5a3e709d1f98659c06`）。

## 改动（kernel/src/wfo.rs）
- 修复键盘链接焦点：`FOC = (FOC + 1) % 8` 改为按实际链接数 `next_focus(FOC, LN)`（页面链接 >8 时不再跳过/越界；`LN=0` 安全归零）；Enter 打开前若 FOC 越界归零。
- 修复历史导航：抽出 `nav_to()`，点击/键盘/返回后统一重置 `SCROLL=0` 与 `FOC=0`；历史满 12 条时左移保留最近记录并追加新页，修复满历史时当前页记录被覆盖的问题。
- 修复 `row` 卡片硬截断：改为「标题一行 + 正文整行宽自动换行（最多按宽度分行）」，不再在窗口中点截断长文本；卡片高度随行数变化。
- 新增内部页 `wfo://status`（wfOS 2.2 现状与支持：列已完成/第一方应用/未完成边界与爱发电/B站/GitHub/下载站；未完成不写成已支持）；首页增加入口；`link_id` 内部页 0..3、`run`=4、未知=5。
- 扩展 WFO 自检：页面数 4、status/run/未知链接映射、`next_focus` 边界（0/0、7/12、11/12、0/3）；`[sec] 合计 12 PASS / 0 FAIL` 仍通过。

## 实测（PASS）
- 开始菜单打开 WFO：`wfo-start.png`（显示 Novara、能力卡片、首页链接，卡片正文完整换行）。
- Enter 激活首个链接 → `wfo-engines.png`（`wfo://engines`）。
- 返回按钮回到首页后 Tab×2 + Enter → `wfo-status.png`（`wfo://status` 完整显示完成/第一方/未完成/支持/下载源码卡片，无截断）。
- 返回按钮 → `wfo-back-start.png`（`wfo://start`）；前进按钮 → `wfo-forward-status.png`（`wfo://status`），后退/前进历史与焦点重置正常。
- 串口 `serial.log` 记录完整启动自检（sec/wfa/drv）与桌面进入；OVMF 冒烟 `uefi-smoke.serial`：`[uefi] image signature OK owner=1 kernel_sha256=6052ff12...`、`[wfa] 3 PASS / 0 FAIL`、`[boot] uefi_verified=1`、desktop。

## 边界
- WFO 仍是自研 HTML 子集（h1/h2/p/row/hr/a/exe、内部页、滚动、链接焦点/历史），无 JS/CSS/表单/外部 HTTP 渲染；status 页只展示文字信息，不支持点击外部 URL。
- 卡片长文本按整行换行后页面变高，依赖滚动条/滚轮/方向键；无增量重排/排版缓存。新 ISO 未重发下载站/Release。
