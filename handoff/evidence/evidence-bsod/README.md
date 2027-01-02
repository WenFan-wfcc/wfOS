# 简洁故障屏（蓝屏）实测

日期：2027-01-02。环境：QEMU 7.2.22 / SeaBIOS / TCG，`-m 512 -vga std`，2560×1600。

最终 ISO sha256 `5b2a7018c82917acc0894d0461fde10e2c768f1eed80093c36e15f8d6f339605`（2,764,800 B，kernel.bin 540,744 B，已移除测试触发钩子并复测正常启动）。

## 设计

- 触发路径：
  - Rust `panic` → `main.rs` 的 `#[panic_handler]` → `bsod::show_at("KERNEL_PANIC", 文件:行)`。
  - 内核态 CPU 异常 → `entry.asm` 的 `isr_fault_stub` 在 CS 环为 0 时切到干净内核栈（`0x1800000`）→ `wf_fault_stop` → `bsod::show("CPU_EXCEPTION", …)`。
- 画面：深蓝底（`#10369C`）、左侧窄亮蓝条、白色/浅蓝/琥珀文字；`: ( ` 大字 + 标题 + 一行说明 + 分隔线 + 停止代码 + 详情 + 底部重启提示。不显示寄存器堆、调用栈、二维码或长串错误码。
- 两种停止代码：`KERNEL_PANIC`（带 `文件:行`）、`CPU_EXCEPTION`（内核态异常）。
- 串口同步输出 `=== wfOS STOP ===`、停止代码与详情，便于无屏抓取。
- 分辨率自适应：2560×1600 用 6×/3×/2× 字号，小屏降档。

## 实测

| 帧/日志 | 触发 | 结果 |
| --- | --- | --- |
| `bsod-panic.png` + `serial-panic.log` | 调试构建中 `Ctrl+Alt+B` 调 `panic!("wfos bsod test")` | 蓝屏显示 `KERNEL_PANIC`、`src\desktop.rs:1031`，串口输出 `=== wfOS STOP ===`；PASS |
| `bsod-fault.png` + `serial-fault.log` | 调试构建中 `Ctrl+Alt+X` 读未映射地址触发页异常（#PF，带 error code） | 蓝屏显示 `CPU_EXCEPTION`、`内核态异常，系统已停止`；串口先有 `F` 再输出 STOP；PASS |
| 最终 ISO 复测 | 按 `Ctrl+Alt+B`（钩子已移除）后仍停在桌面 | 串口最后为 `[kernel] desktop`，无 `=== wfOS STOP ===`；测试钩子已确认不在最终镜像 |

## 边界 / 未做

- 当前 `CPU_EXCEPTION` 是通用文案，未细分异常向量（#PF/#GP/#DF）与 CR2/错误码；后续可在 stub 里压入向量并传给 `wf_fault_stop`。
- 暂无崩溃转储文件、自动重启、安全模式入口或错误上报；蓝屏后只能手动重启（串口留痕）。
- 用户态异常仍走原有路径回到内核、不进入蓝屏（保持现有隔离行为）。
- 画面文字按 16×16 点阵整数倍放大，未使用 TTF；这是为了保证 panic 早期也能显示。
- 故障屏尚未纳入“只认我的签名”的生产签名/验证链。
