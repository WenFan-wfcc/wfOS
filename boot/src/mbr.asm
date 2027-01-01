; wfOS x64 引导扇区 —— 硬盘/软盘（512 字节扇区）与光盘 no-emulation 双模式
; 不依赖 BIOS 返回值：先按 2048 字节光盘块读 cd_base，再按 512 扇区读 LBA 33，最后 CHS 兜底
; 一次读入 stage2(16 扇区=8192B) 与镜像头(4 扇区=2048B)，校验 magic 后交接
; 前 62 字节为合法 FAT12 BPB，兼容虚拟机 BIOS 的软盘仿真检查
; 版权所有 (c) 2026 WenFan_wfcc
BITS 16
ORG 0x7C00
MAGIC equ 0x34464857
DATA_LBA equ 33
LOADB equ 20
jmp short start
nop
db 'WFS64   '
dw 512
db 1
dw 1
db 2
dw 224
dw 2880
db 0xF0
dw 9
dw 18
dw 2
dd 0
dd 0
db 0
db 0
db 0x29
dd 0x57534601
db 'WFS64BOOT  '
db 'FAT12   '
start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti
    mov [drive], dl
    mov dword [0x4FF0], 0
    mov byte [0x4FF4], 1
    mov word [cnt], 5
    mov eax, [cd_base]
    call rd
    jc .t2
    cmp dword [0x2600], MAGIC
    je .go
.t2:
    mov byte [0x4FF4], 0
    mov word [cnt], LOADB
    mov eax, DATA_LBA
    call rd
    jnc .c1
    call rd_chs
    jnc .c1
    jmp $
.c1:
    cmp dword [0x2600], MAGIC
    je .go
    jmp $
.go:
    jmp 0x0000:0x0600
rd:                         ; eax=LBA，[cnt]=单位数，缓冲区 0000:0600
    mov [dap_lba], eax
    mov dword [dap_lba+4], 0
    mov ax, [cnt]
    mov [dap_cnt], ax
    mov word [dap_off], 0x0600
    mov word [dap_seg], 0
    mov si, dap
    mov dl, [drive]
    mov ah, 0x42
    int 0x13
    ret
rd_chs:                     ; 逐扇区 CHS 兜底（每道 18 扇区 / 2 头）
    pusha
    mov eax, DATA_LBA
    mov word [dst], 0x0600
    mov cx, LOADB
.a:
    push cx
    push eax
    mov edx, eax
    xor edx, edx
    mov ebx, 18
    div ebx
    inc dl
    mov cl, dl
    xor edx, edx
    mov ebx, 2
    div ebx
    mov dh, dl
    mov ch, al
    xor ax, ax
    mov es, ax
    mov bx, [dst]
    mov dl, [drive]
    mov ax, 0x0201
    int 0x13
    pop eax
    pop cx
    jc .f
    inc eax
    add word [dst], 512
    loop .a
    popa
    clc
    ret
.f:
    popa
    stc
    ret
dap: db 0x10, 0
dap_cnt: dw 0
dap_off: dw 0
dap_seg: dw 0
dap_lba: dq 0
cnt: dw 0
dst: dw 0
drive: db 0
cdmark: db 'CDB'
cd_base: dd 0
times 446-($-$$) db 0
times 64 db 0
dw 0xAA55
