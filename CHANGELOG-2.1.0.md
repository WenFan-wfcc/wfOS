# 文凡 OS 2.1.0（2027-01-01）

## 新增与修复

- 内存上限改按 64 位空间：引导期用 BIOS E820 取真实内存分布，页表改用 1GB 大页，identity 映射覆盖 512GB；CPU 不支持 1GB 页时自动回退 2MB 页 / 4GB。实测 `-cpu max` 下 `map_top=512GB`，`-cpu qemu64` 下 `map_top=4GB`。
- SATA AHCI 驱动打通（之前 AHCI 模式下看不到盘、识别不出容量）：修 PRDT 字节数写错字段、命令头写 slot 0 却触发 slot 1、把 D2H FIS 完成信号当错误三个根因。实测 130GB SATA 盘 `sectors=272629760` 精确，安装到 `lba=272626760` 并读回校验通过。
- 光驱改批量读：stage2 逐扇区 int13h 改 EDD 批量读（一次最多 64 扇区，失败回退逐扇区），q35 场景不再卡在 `load`。
- 许可换成 WFSAL-2.0：源码仅公开供阅读，禁止任何商业使用，禁止任何修改（含非商业），禁止再分发。

## 自检结果

- 密码学/TLS 13 项 PASS；安全隔离 12 PASS / 0 FAIL；注册表 6 PASS；PE 兼容层 6 PASS；用户态越权隔离 PASS。
- 回归：`-cpu max -m 3500` / `-cpu qemu64 -m 3500` / `-m 512` / `-m 64` / `-vga cirrus` 均 28 PASS、0 PANIC；2GB 盘安装 + 从盘启动 29 PASS。

## 未做到

- 4GB 以上内存未真机实测：执行机总内存只有 4GB，QEMU 开 `-m 4096` 直接报 `cannot set up guest memory`。上一版报告中“`-m 4096` 零输出”已定性为宿主内存不足，不是系统缺陷。
- 内核分配器运行期超过 4GB 的映射未测（引导页表层面已打通）。
- `-machine q35` + AHCI 光驱在 UEFI 侧本次未复测（本机无 OVMF）。
