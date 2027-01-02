# 目录地图

```
START-HERE.md        入口
02-STATUS.md         权威数字与状态
04-BUILD.md          构建/运行/测试命令
05-RULES.md          接手规则
06-NEXT.md           下一步队列
07-CREDENTIALS.md    凭据需求（不含真实值）
check.sh             三问自检（BUILD / RUN / VERSION）
dist/                最终 ISO、SHA256SUMS.txt
src/                 当前源码快照（GitHub main 1cd54c4 对应）
  boot/ kernel/ user/ demo/ server/ drivers/ store/ packages/ targets/ tools/
  build/assets/      构建所需字体/云配置/示例文件（不含 build/out）
docs/                全部规范、踩坑、交付边界、证据 README（含 2.2-交付与边界.md）
evidence/            各轮证据目录副本（evidence-usb-hid、evidence-wfa-persist、...）
tools/               自动化/签名/打包脚本（src/tools 的便捷副本）
tests/               QEMU SeaBIOS / OVMF 冒烟脚本
vm/                  VMware 模板
```

关键入口：
- 最终状态与边界：`docs/2.2-交付与边界.md`
- 构建：`04-BUILD.md` / `src/build.sh`
- 证据总索引：`docs/evidence-final/README.md`（本轮）及各 `evidence-*/README.md`
- 新增驱动/持久化实现：`src/kernel/src/{nvme,uhci,hda,persist,acpi,pci,drivers,catalog}.rs`
