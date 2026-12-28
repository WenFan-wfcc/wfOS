; wfOS x64 stage2：VBE 取最高分辨率线性帧缓冲 → 载内核/内存盘 → 4GB 恒等映射 → 长模式
; 版权所有 (c) 2026 WenFan_wfcc
; 内存布局：BOOTINFO=0x5000  DAP=0x8F00  VBE控制器=0x9000  模式信息=0x9200
;           内核=0x10000  页表=0x80000  内存盘=0x200000
BITS 16
ORG 0x600
BOOTINFO equ 0x5000
CTRLINFO equ 0x9000
MODINFO  equ 0x9200
HDRBUF   equ 0x8F00
stage2:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti
    mov [drive], dl
    call serial_init
    mov si, msg_boot
    call puts
    call a20_on
    call vbe_init
    call load_image
    mov byte [char], 'p'
    call putc
    call build_paging
    mov byte [char], 'q'
    call putc
    mov si, msg_lm
    call puts
    call enter_long
    jmp $

serial_init:
    mov dx, 0x3F9
    xor al, al
    out dx, al
    mov dx, 0x3FB
    mov al, 0x80
    out dx, al
    mov dx, 0x3F8
    mov al, 1
    out dx, al
    mov dx, 0x3F9
    xor al, al
    out dx, al
    mov dx, 0x3FB
    mov al, 0x03
    out dx, al
    mov dx, 0x3FA
    mov al, 0xC7
    out dx, al
    mov dx, 0x3FC
    mov al, 0x03
    out dx, al
    ret

putc:
    pusha
    mov al, [char]
    mov ah, 0x0E
    mov bx, 0x0007
    int 0x10
    mov dx, 0x3FD
.w:
    in al, dx
    test al, 0x20
    jz .w
    mov al, [char]
    mov dx, 0x3F8
    out dx, al
    popa
    ret

puts:
    pusha
    mov bx, si
.l:
    mov al, [bx]
    test al, al
    jz .d
    mov [char], al
    call putc
    inc bx
    jmp .l
.d:
    popa
    ret

hex16:
    pusha
    mov cx, 4
.l:
    rol ax, 4
    mov bx, ax
    and bx, 0x000F
    mov dl, [hexd+bx]
    mov [char], dl
    call putc
    loop .l
    popa
    ret

puthex32:
    push eax
    shr eax, 16
    call hex16
    pop eax
    call hex16
    ret

a20_on:
    in al, 0x92
    or al, 0x02
    and al, 0xFE
    out 0x92, al
    ret

; 遍历 VBE 模式表：取 32bpp、支持线性帧缓冲、宽≤3840 高≤2160 中面积最大的那一个
vbe_init:
    mov dword [CTRLINFO], 0x32454256
    mov ax, 0x4F00
    mov di, CTRLINFO
    int 0x10
    cmp ax, 0x004F
    jne .fail
    mov si, [CTRLINFO+0x0E]
    mov ax, [CTRLINFO+0x10]
    mov fs, ax
    mov bx, si
    mov dword [bestarea], 0
.scan:
    mov cx, [fs:bx]
    cmp cx, 0xFFFF
    je .pick
    add bx, 2
    mov ax, 0x4F01
    mov di, MODINFO
    int 0x10
    cmp ax, 0x004F
    jne .scan
    mov dx, [MODINFO]
    test dx, 0x0001
    jz .scan
    test dx, 0x0010
    jz .scan
    test dx, 0x0080
    jz .scan
    cmp byte [MODINFO+0x19], 32
    jne .scan
    movzx eax, word [MODINFO+0x12]
    movzx edx, word [MODINFO+0x14]
    cmp eax, 3840
    ja .scan
    cmp edx, 2160
    ja .scan
    imul eax, edx
    cmp eax, [bestarea]
    jbe .scan
    mov [bestarea], eax
    mov [bestmode], cx
    jmp .scan
.pick:
    cmp dword [bestarea], 0
    je .fail
    mov ax, 0x4F01
    mov cx, [bestmode]
    mov di, MODINFO
    int 0x10
    cmp ax, 0x004F
    jne .fail
    mov ax, 0x4F02
    mov bx, [bestmode]
    or bx, 0x4000
    int 0x10
    cmp ax, 0x004F
    jne .fail
    mov eax, [MODINFO+0x28]
    test eax, eax
    jz .fail
    mov [BOOTINFO+4], eax
    movzx eax, word [MODINFO+0x10]
    mov [BOOTINFO+16], eax
    movzx eax, word [MODINFO+0x12]
    mov [BOOTINFO+8], eax
    movzx eax, word [MODINFO+0x14]
    mov [BOOTINFO+12], eax
    movzx eax, byte [MODINFO+0x19]
    mov [BOOTINFO+20], eax
    mov si, msg_vbe
    call puts
    mov eax, [BOOTINFO+4]
    call puthex32
    mov si, msg_mul
    call puts
    mov eax, [BOOTINFO+16]
    call puthex32
    mov si, msg_x
    call puts
    mov eax, [BOOTINFO+8]
    call puthex32
    mov si, msg_mul2
    call puts
    mov eax, [BOOTINFO+12]
    call puthex32
    mov si, msg_crlf
    call puts
    ret
.fail:
    mov si, msg_novbe
    call puts
    jmp $

load_image:
    mov dword [BOOTINFO], 0x34464857
    xor ax, ax
    mov es, ax
    mov bx, HDRBUF
    mov eax, 9
    call read_sec
    jc .bad
    mov eax, [HDRBUF+8]
    mov [klba], eax
    mov ax, [HDRBUF+12]
    mov [ksect], ax
    mov eax, [HDRBUF+16]
    mov [rlba], eax
    mov ax, [HDRBUF+20]
    mov [rsect], ax
    mov eax, [HDRBUF+24]
    mov [BOOTINFO+24], eax
    mov eax, [HDRBUF+28]
    mov [BOOTINFO+28], eax
    mov si, msg_kern
    call puts
    movzx eax, word [ksect]
    call puthex32
    mov si, msg_ram
    call puts
    movzx eax, word [rsect]
    call puthex32
    mov si, msg_crlf
    call puts
    mov si, msg_L
    call puts
    mov edi, 0x10000
    mov eax, [klba]
    mov cx, [ksect]
    call load_range
    mov edi, 0x80000
    mov eax, [rlba]
    mov cx, [rsect]
    call load_range
    ret
.bad:
    mov si, msg_hdr
    call puts
    jmp $

; edi=线性目标, eax=起始 LBA, cx=扇区数（逐扇区 EDD/CHS 兜底）
load_range:
    pusha
    mov [cur_lba], eax
    mov [cur_dest], edi
    mov [left], cx
.loop:
    mov cx, [left]
    test cx, cx
    jz .done
    mov eax, [cur_lba]
    mov edi, [cur_dest]
    mov bx, di
    and bx, 0x000F
    shr edi, 4
    mov es, di
    mov byte [char], 'x'
    call putc
    call read_sec
    jc .err
    mov byte [char], 'y'
    call putc
    inc dword [cur_lba]
    add dword [cur_dest], 512
    dec word [left]
    jmp .loop
.done:
    xor ax, ax
    mov es, ax
    popa
    ret
.err:
    mov si, msg_disk
    call puts
    jmp $

read_sec:
    pusha
    mov [buf_off], bx
    mov [buf_seg], es
    mov [lba], eax
    mov dword [dap_lba], eax
    mov dword [dap_lba+4], 0
    mov word [dap_cnt], 1
    mov [dap_off], bx
    mov [dap_seg], es
    mov si, dap
    mov dl, [drive]
    mov ah, 0x42
    int 0x13
    jnc .ok
    call read_chs
    jc .fail
.ok:
    popa
    clc
    ret
.fail:
    popa
    stc
    ret

read_chs:
    pusha
    mov ecx, 18
    mov ebp, 2
    cmp byte [drive], 0x80
    jb .geo
    mov ecx, 63
    mov ebp, 16
.geo:
    mov eax, [lba]
    xor edx, edx
    div ecx
    inc dl
    mov [chs_sec], dl
    xor edx, edx
    div ebp
    mov dh, dl
    mov ch, al
    mov cl, [chs_sec]
    shr eax, 8
    and al, 0x03
    shl al, 6
    or cl, al
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov bx, [buf_off]
    mov ax, [buf_seg]
    mov es, ax
    mov dl, [drive]
    mov ax, 0x0201
    int 0x13
    popa
    jc .bad
    clc
    ret
.bad:
    stc
    ret

build_paging:
    cld
    mov ax, 0x9000
    mov es, ax
    xor di, di
    xor eax, eax
    mov ecx, 0x6000/4
    rep stosd
    mov eax, 0x91003
    mov [es:0x0000], eax
    mov eax, 0x92003
    mov [es:0x1000], eax
    mov eax, 0x93003
    mov [es:0x1008], eax
    mov eax, 0x94003
    mov [es:0x1010], eax
    mov eax, 0x95003
    mov [es:0x1018], eax
    mov ax, 0x9200
    mov es, ax
    xor di, di
    mov edx, 0
    mov cx, 2048
.fill:
    mov eax, edx
    or eax, 0x83
    mov [es:di], eax
    add di, 8
    add edx, 0x200000
    loop .fill
    xor ax, ax
    mov es, ax
    ret

enter_long:
    lgdt [gdt_ptr]
    mov eax, cr4
    or eax, 0x20
    mov cr4, eax
    mov ecx, 0xC0000080
    rdmsr
    or eax, 0x100
    wrmsr
    mov eax, 0x90000
    mov cr3, eax
    mov eax, cr0
    or eax, 0x80000001
    mov cr0, eax
    jmp dword 0x08:0x10000

align 8
gdt:
    dq 0
    dq 0x00AF9A000000FFFF
    dq 0x00CF92000000FFFF
gdt_ptr:
    dw 23
    dd gdt

dap: db 0x10, 0
dap_cnt: dw 0
dap_off: dw 0
dap_seg: dw 0
dap_lba: dq 0
drive: db 0
char: db 0
klba: dd 0
ksect: dw 0
rlba: dd 0
rsect: dw 0
best: dw 0
bestarea: dd 0
bestmode: dw 0
cur_lba: dd 0
cur_dest: dd 0
left: dw 0
buf_off: dw 0
buf_seg: dw 0
lba: dd 0
chs_sec: db 0
chs_cyl: dd 0
hexd: db '0123456789ABCDEF'
msg_boot: db 'wfOS x64 bootloader (c) 2026 WenFan_wfcc', 13, 10, 0
msg_vbe: db 'vbe fb=', 0
msg_mul: db ' pitch=', 0
msg_mul2: db 'x', 0
msg_x: db ' res=', 0
msg_crlf: db 13, 10, 0
msg_novbe: db 'no linear framebuffer', 13, 10, 0
msg_kern: db 'kernel sectors=', 0
msg_ram: db ' ramdisk sectors=', 0
msg_lm: db 'enter long mode', 13, 10, 0
msg_hdr: db 'bad image header', 13, 10, 0
msg_disk: db 'ata read error', 13, 10, 0
msg_L: db 'load', 13, 10, 0
times 4096-($-$$) db 0
