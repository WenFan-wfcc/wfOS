// wfOS x64 引导 MBR —— 版权所有 (c) 2026 WenFan_wfcc
// 读取 LBA 1..8 的 stage2 到 0000:0600 并跳转
BITS 16
org 0x7C00
start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti
    mov [drive], dl
    mov si, dap
    mov ah, 0x42
    int 0x13
    jc chs
    jmp 0x0000:0x0600
chs:
    mov ax, 0x0201
    mov cx, 0x0002
    xor dh, dh
    mov bx, 0x0600
    mov al, 1
    mov dl, [drive]
    int 0x13
    jc fail
    mov ah, 0x02
    mov al, 7
    mov cl, 3
    mov bx, 0x0800
    int 0x13
    jc fail
    jmp 0x0000:0x0600
fail:
    mov si, msg
    mov ah, 0x0E
    mov bx, 0x0007
.l:
    lodsb
    test al, al
    jz $
    int 0x10
    jmp .l
drive: db 0
msg: db 'wfOS boot error', 13, 10, 0
align 4
dap: db 0x10, 0
dap_cnt: dw 8
dap_off: dw 0x0600
dap_seg: dw 0
dap_lba: dq 1
times 510-($-$$) db 0
dw 0xAA55
