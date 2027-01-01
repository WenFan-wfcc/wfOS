# 文凡 OS 2.1.x（2027-01-01 后续）

## 本轮（桌面 + 高位内存 + 测试版权限后台）

- 内存布局重排：内核 `0x100000`、页表 `0x2000000`、WFS 内存盘 `0x2100000`，低 1MB 只留引导；BIOS stage2 改用 unreal 模式 FS/GS 平坦缓存做高位装载，UEFI 装载器同步改高位。内核文件 513 KB 级已超过旧 512,000 B 限制并可启动。
- 显示：BIOS VBE 与 UEFI GOP 都改为在 3840×2160 以内选最大 32bpp 线性模式；桌面默认软件双缓冲（按分辨率从高位连续页池分配，低配/非 32bpp 自动回退），光标局部更新只拷贝脏矩形。
- 桌面自动化：新增 QEMU QMP 外部截图/移动/点击/按键封装 `tools/wfos_auto.py` 与文档 `docs/自动化测试通道.md`。
- 云端：`os.mcwfcc.win` Worker 新增开发者注册/登录、管理员审批/停用/删除、测试版下载门禁、试用/测试版权限 API、邮件线索后台；保留原激活码逻辑。源码在 `server/os-worker/`。
- wfOS 端：试用/测试版改为实时请求后台 `/api/trial`、`/api/beta/check`，后台不可用或未注册/待审批/停用都会明确拒绝并提示；「开发者计划」邮箱改为真实上报 `/api/dev/lead`。
- 版本/构建脚本：`build.sh` 在保留 Linux 路径的同时兼容 Windows Git Bash 的 nightly + llvm-objcopy；Linux 构建行为不变。

## 已验证

- QEMU SeaBIOS：2560×1600×32 进桌面；QEMU OVMF：2048×2048×32 进桌面；VMware BIOS：2048×1536×32 进桌面；VMware UEFI：2048×1536×32 进桌面。四套均 12 项安全自检 PASS / 0 FAIL，帧存 `docs/evidence-2.1.x/`。
- `os.mcwfcc.win` curl 验证全 PASS（首页 200、/admin 302、注册、审批、登录下载、未注册/待审批/停用 403、试用/测试版校验、线索）。
- 安全扫描：仓库及历史无口令/令牌/私钥；Cloudflare 令牌未入库。

## 未做到 / 未验证

见仓库根目录《本轮完成记录.md》三栏。

---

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
