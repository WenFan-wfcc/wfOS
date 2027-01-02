# wfOS x64 · 1.0 攻防自检报告

自检入口：启动时 `sec::selftest()` 顺序执行，结果写串口；桌面「文凡安全」窗口展示同一组结论。

## 一、自检项（8 / 8 PASS）
| 攻击面 | 测试方法 | 结果 |
|---|---|---|
| 内核页表隔离 | 读 CR3 走四级页表，检查 0x10000 所在页 U 位 | 内核映射 U=0，用户态不可访问 |
| 用户窗口权限 | `map_user` 后逐级检查 PML4/PDPT/PD/PT 的 U 位 | 四级均 U=1 |
| WFS inode 越界 | `read(0)` 与 `read(0xFFFFFFFF)` | 均返回 0，无越界读 |
| WFS 错位魔数 | 把卷基址偏移 4KB 后再 `valid()` | 拒绝挂载 |
| 图像解码边界 | 96 字节全 0xFF 垃圾喂 `png::decode` | 返回失败，不崩 |
| TLS 证书链 | 空链调 `verify_chain` | 拒绝 |
| PE 导出名匹配 | `KERNEL32.DLL/gettickcount` 大小写混写 + 未知符号 | 命中 / 返回 None |
| WFS 目录项长度 | 目录项 `nlen` 截断到 56 字节后再比较 | 正常 find |

## 二、攻击载荷（真实 ring3 越权）
`user/attack` 编译为 `attack.wfx`，在 ring3 直接 `mov rax,[0x10000]` 读内核内存。

- 修复前：`isr_fault_stub` 只打印 `F` 然后 `cli; hlt`——**任何用户态异常都会让整机死机**（无蓝屏、无进程终止），这是本轮发现的高危缺陷。
- 修复后：异常处理读栈上 CS 的 RPL，`RPL==3` 时切回内核返回栈（等价 `wf_user_exit_to_kernel`），打印 `U` 并让 `run()` 继续；仅 ring0 异常才停机。
- 实测：串口输出 `[attack] probe kernel 0x10000 from ring3` → `U` → `exit ok` → `[sec] 用户态越权访问已被隔离，系统继续运行`，随后正常进入桌面。

## 三、过程中修掉的真实漏洞
1. **用户态异常无隔离**：原来等于没做异常恢复，一个野指针就死机。
2. **WFS inode 无边界检查**：`inode(ino)` 里 `ino-1` 在 `ino==0` 时下溢为 0xFFFFFFFF，`o` 变得极大导致越界读；现限制 `1..=4096` 且 `o+128 <= DISK`。
3. **WFS 目录项名长度无上限**：`nlen` 取自磁盘 u16，最大 65535，可让 `from_raw_parts` 跨越 1KB 块读到卷外；现截断到 56。
4. **WFS 块指针无校验**：`read` 里 `blks[b]*BS + offset + n` 可能超出 192KB 卷；现逐块判断 `src+n <= DISK`。

## 四、已知限制（未在 1.0 内解决）
- 异常处理依赖「单进程串行运行」模型：`wf_run_user` 一次只跑一个载荷，尚未做多进程调度下的 per-process 栈切换。
- 无抢占：用户态死循环仍会占住 CPU。
- 内存管理无页回收/配额，`map_user` 反复调用会持续吃物理页。
- 兼容层只有导出名表（52 库 143 项），尚未解析 PE 导入表做真实绑定。
