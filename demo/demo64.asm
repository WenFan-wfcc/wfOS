// wfOS x64 ring3 演示 —— 直接走内核 int 0x40（由 mkpe.py 打成真 PE64）
// 版权所有 (c) 2026 WenFan_wfcc
BITS 64
org 0x8000101000
start:
    sub rsp, 40
    mov dword [rsp+32], 0
    mov qword [rsp+24], 0
    mov dword [rsp+16], 0x28
    lea rdx, [rel msg1]
    mov r8d, 41
    mov ecx, 1
    mov qword [rsp+8], 0
    mov qword [rsp], 0
    mov r9d, 0x8000102040
    call qword [r9]
    lea rdx, [rel msg2]
    mov r8d, 44
    mov ecx, 1
    mov qword [rsp+8], 0
    mov r9d, 0x8000102048
    call qword [r9]
    mov ecx, 0
    mov r9d, 0x8000102048
    call qword [r9]
    jmp $
msg1: db 'Hello from a real Win64 PE running on wfOS x64', 10, 0
msg2: db 'kernel32!WriteFile -> wfOS syscall -> console', 10, 0
