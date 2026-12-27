// wfOS x64 32 位演示 —— 通过 IAT 桩切到 compat 模式（由 mkpe.py 打成真 PE32）
// 版权所有 (c) 2026 WenFan_wfcc
BITS 32
org 0x401000
start:
    push 0
    push 0
    push 45
    push msg1
    push 1
    call dword [0x402040]
    push 0
    push 0
    push 46
    push msg2
    push 1
    call dword [0x402040]
    push 0
    call dword [0x402044]
    jmp $
msg1: db 'Hello from a real Win32 PE running on wfOS x64', 10, 0
msg2: db 'kernel32!WriteFile -> 32-bit thunk -> wfOS syscall', 10, 0
