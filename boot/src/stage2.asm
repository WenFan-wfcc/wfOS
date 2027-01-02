; wfOS x64 stage2：VBE 取线性帧缓冲 → 载内核/内存盘 → 4GB 恒等映射 → 长模式
; 版权所有 (c) 2026 WenFan_wfcc
; 内存布局：BOOTINFO=0x5000  DAP=0x8F00  VBE控制器=0x9000  模式信息=0x9200
;           高位最终布局：内核=0x100000 页表=0x2000000 内存盘=0x2100000
;           低 1MB 只保留引导阶段代码/数据与临时页表暂存区 0x98000
BITS 16
ORG 0x600
BOOTINFO equ 0x5000
CTRLINFO equ 0x9000
MODINFO  equ 0x9200
HDRBUF   equ 0x8000
HDR_LBA  equ 49
BOUNCE_SEG equ 0x9300
BOUNCE_LIN equ 0x93000           ; stage2 16 扇区之后为镜像头（数据区起 33 + 16）
PT_STAGE   equ 0x98000           ; 低端临时页表（构建后整块复制到高位）
PT_HIGH    equ 0x2000000         ; PML4 最终高位地址（0x2000000..0x2005FFF）
KERNEL_HI  equ 0x100000          ; 内核最终装载地址
RAMDISK_HI equ 0x2100000         ; WFS 内存盘最终装载地址
stage2:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti
    mov [drive], dl
    mov eax, [0x4FF0]
    mov [base], eax
    call serial_init
    mov si, msg_boot
    call puts
    call a20_on
    call vbe_init
    call load_image
    call e820_detect
    call build_paging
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
    mov byte [wantbpp], 32
.tier:
    mov bx, [CTRLINFO+0x0E]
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
    mov al, [MODINFO+0x19]
    cmp al, [wantbpp]
    jne .scan
    movzx eax, word [MODINFO+0x12]
    movzx edx, word [MODINFO+0x14]
    cmp ax, [limitw]
    ja .scan
    cmp dx, [limith]
    ja .scan
    imul eax, edx
    cmp eax, [bestarea]
    jbe .scan
    mov [bestarea], eax
    mov [bestmode], cx
    jmp .scan
.pick:
    cmp dword [bestarea], 0
    jne .have
    cmp byte [wantbpp], 32
    jne .t24
    mov byte [wantbpp], 24
    jmp .tier
.t24:
    cmp byte [wantbpp], 24
    jne .t16
    mov byte [wantbpp], 16
    jmp .tier
.t16:
    cmp byte [round], 0
    jne .fail
    mov byte [round], 1
    mov byte [wantbpp], 32
    mov word [limitw], 1024
    mov word [limith], 768
    jmp .tier
.have:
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
    je .setok
    cmp byte [round], 0
    jne .fail
    mov byte [round], 1
    mov byte [wantbpp], 32
    mov word [limitw], 1024
    mov word [limith], 768
    jmp .tier
.setok:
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
    mov dword [BOOTINFO+48], 0
    mov dword [BOOTINFO+56], 0
    mov dword [BOOTINFO+60], 0
    xor ax, ax
    mov es, ax
    cmp byte [0x4FF4], 1
    jne .disk
    mov word [unit], 2048
    mov si, 0x2600
    mov di, HDRBUF
    mov cx, 256
    rep movsd
    jmp .parsed
.disk:
    mov word [unit], 512
    mov bx, HDRBUF
    mov eax, HDR_LBA
    call read_sec
    jc load_bad
.parsed:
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
    mov edi, KERNEL_HI
    mov eax, [klba]
    mov cx, [ksect]
    call load_high
    mov edi, RAMDISK_HI
    mov eax, [rlba]
    mov cx, [rsect]
    call load_high
    ret
; 进入一次 unreal 模式：回到实模式后仍保留 FS/GS 的 base=0、limit=4GB 隐藏缓存。
; 后续 BIOS 磁盘读取仍用普通实模式段，拷贝到高位内存用 FS/GS 即可，不再反复切保护模式。
unreal_on:
    pushad
    cli
    lgdt [gdt_ptr]
    mov eax, cr0
    or al, 1
    mov cr0, eax
    jmp dword 0x18:pm_unreal
bits 32
pm_unreal:
    mov ax, 0x10
    mov fs, ax
    mov gs, ax
    jmp 0x20:ru16_pm
bits 16
ru16_pm:
    mov eax, cr0
    and al, 0xFE
    mov cr0, eax
    ; PE 已清零，此 far jump 按实模式解释：CS=0、IP=ru16（不能用 0x20，实模式段基址会变成 0x200）
    jmp 0x0000:ru16
ru16:
    sti
    popad
    ret

; 拷贝：FS:[ESI] -> GS:[EDI]，ECX 字节（ESI/EDI 是线性地址，可 >1MB）
copy_fg:
    pushad
    cli
    mov ebx, esi
    mov edx, edi
    test ecx, ecx
    jz .done
.loop:
    mov al, fs:[ebx]
    mov gs:[edx], al
    inc ebx
    inc edx
    dec ecx
    jnz .loop
.done:
    sti
    popad
    ret

; eax=起始LBA cx=扇区数 edi=目标线性地址（可超过 1MB，绕开 16 位段上限）
load_high:
    pusha
    mov [cur_lba], eax
    mov [dest_lin], edi
    mov [left], cx
.loop:
    mov cx, [left]
    test cx, cx
    jz .done
    cmp cx, 8
    jbe .ok
    mov cx, 8
.ok:
    mov [chunk], cx
    mov eax, [cur_lba]
    add eax, [base]
    mov [dap_lba], eax
    mov dword [dap_lba+4], 0
    mov [dap_cnt], cx
    mov word [dap_off], 0
    mov ax, BOUNCE_SEG
    mov [dap_seg], ax
    mov si, dap
    mov al, 'e'
    mov dx, 0x3F8
    out dx, al
    mov dl, [drive]
    mov ax, 0x4200
    int 0x13
    jnc .fine
    mov al, 'F'
    mov dx, 0x3F8
    out dx, al
    jmp .fail
.fine:
    mov al, 'r'
    mov dx, 0x3F8
    out dx, al
    movzx eax, word [chunk]
    movzx ebx, word [unit]
    imul eax, ebx
    mov [nbytes], eax
    mov esi, BOUNCE_LIN
    mov edi, [dest_lin]
    mov ecx, eax
    call unreal_on
    ; FS/GS 是 unreal 模式下保留的 4GB 平坦缓存，直接拷贝到高位，不再每块切保护模式
    call copy_fg
    mov al, 'c'
    mov dx, 0x3F8
    out dx, al

    mov eax, [nbytes]
    add [dest_lin], eax
    movzx eax, word [chunk]
    add [cur_lba], eax
    mov ax, [chunk]
    sub [left], ax
    jmp .loop
.done:
    mov al, 'd'
    mov dx, 0x3F8
    out dx, al
    popa
    ret
.fail:
    mov si, msg_rbad
    call puts
    jmp $

; 借保护模式做 32 位平面拷贝：esi 源 edi 目标（可 >1MB） ecx 字节数
copy_hi:
    pushad
    push ds
    push es
    cli
    lgdt [gdt_ptr]
    mov eax, cr0
    or al, 1
    mov cr0, eax
    jmp dword 0x18:pm_hi
bits 32
pm_hi:
    cld
    mov al, '1'
    mov dx, 0x3F8
    out dx, al
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    rep movsb
    mov al, '2'
    mov dx, 0x3F8
    out dx, al
    jmp 0x20:pm16
bits 16
pm16:
    mov al, '3'
    mov dx, 0x3F8
    out dx, al
    mov eax, cr0
    and al, 0xFE
    mov cr0, eax
    mov al, '4'
    mov dx, 0x3F8
    out dx, al
    mov ax, 0
    mov ds, ax
    mov es, ax
    sti
    pop es
    pop ds
    popad
    ret
rm_hi:
    mov al, '3'
    mov dx, 0x3F8
    out dx, al
    mov ax, 0
    mov ds, ax
    mov es, ax
    sti
    pop es
    pop ds
    popad
    ret

load_bad:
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
    cmp cx, 8
    jbe .n_ok
    mov cx, 8
.n_ok:
    mov eax, [cur_lba]
    mov edi, [cur_dest]
    mov bx, di
    and bx, 0x000F
    shr edi, 4
    mov es, di
    mov edx, [base]
    add eax, edx
    mov [lba], eax
    mov dword [dap_lba], eax
    mov dword [dap_lba+4], 0
    mov [dap_cnt], cx
    mov [dap_off], bx
    mov [dap_seg], es
    push cx
    mov si, dap
    mov dl, [drive]
    mov ah, 0x42
    int 0x13
    pop cx
    jc .one
    movzx eax, cx
    add [cur_lba], eax
    movzx ebx, word [unit]
    imul eax, ebx
    add [cur_dest], eax
    sub [left], cx
    jmp .loop
.one:
    mov cx, 1
    mov eax, [cur_lba]
    mov edi, [cur_dest]
    mov bx, di
    and bx, 0x000F
    shr edi, 4
    mov es, di
    call read_sec
    jc .err
    inc dword [cur_lba]
    movzx ebx, word [unit]
    add [cur_dest], ebx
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
    mov edx, [base]
    add eax, edx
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
    push es
    pushad
    cld
    mov eax, 0x80000000
    cpuid
    cmp eax, 0x80000001
    jb .p2m
    mov eax, 0x80000001
    xor ecx, ecx
    cpuid
    test edx, 0x04000000
    jz .p2m
    mov ax, 0x9800
    mov es, ax
    xor di, di
    xor eax, eax
    mov ecx, 0x800
    rep stosd
    mov dword [es:0x0000], (PT_HIGH + 0x1000) | 3
    mov ax, 0x9900
    mov es, ax
    xor di, di
    xor edx, edx
    xor ebx, ebx
    mov cx, 512
.f1:
    mov eax, edx
    or eax, 0x83
    mov [es:di], eax
    mov [es:di+4], ebx
    add di, 8
    add edx, 0x40000000
    adc ebx, 0
    dec cx
    jnz .f1
    mov dword [BOOTINFO+40], 0
    mov dword [BOOTINFO+44], 0x80
    jmp .out
.p2m:
    mov ax, 0x9800
    mov es, ax
    xor di, di
    xor eax, eax
    mov ecx, 0x6000/4
    rep stosd
    mov eax, (PT_HIGH + 0x1000) | 3
    mov [es:0x0000], eax
    mov eax, (PT_HIGH + 0x2000) | 3
    mov [es:0x1000], eax
    mov eax, (PT_HIGH + 0x3000) | 3
    mov [es:0x1008], eax
    mov eax, (PT_HIGH + 0x4000) | 3
    mov [es:0x1010], eax
    mov eax, (PT_HIGH + 0x5000) | 3
    mov [es:0x1018], eax
    mov ax, 0x9A00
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
    mov dword [BOOTINFO+40], 0
    mov dword [BOOTINFO+44], 1
.out:
    xor ax, ax
    mov es, ax
    ; 把低端暂存页表整块复制到高位，低端副本随后不再使用
    mov esi, PT_STAGE
    mov edi, PT_HIGH
    mov ecx, 0x6000
    call unreal_on
    call copy_fg
    popad
    pop es
    ret

e820_detect:
    pusha
    push es
    xor ax, ax
    mov es, ax
    mov dword [e820_cnt], 0
    mov di, 0x4000
    xor ebx, ebx
.loop:
    mov eax, 0xE820
    mov edx, 0x534D4150
    mov ecx, 24
    mov dword [es:di+20], 1
    int 0x15
    jc .done
    cmp eax, 0x534D4150
    jne .done
    cmp dword [es:di+16], 0
    je .next
    add di, 24
    inc dword [e820_cnt]
    cmp dword [e820_cnt], 200
    jae .done
.next:
    test ebx, ebx
    jz .done
    jmp .loop
.done:
    mov eax, [e820_cnt]
    mov [BOOTINFO+32], eax
    mov dword [BOOTINFO+36], 0x4000
    pop es
    popa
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
    mov eax, PT_HIGH
    mov cr3, eax
    mov eax, cr0
    or eax, 0x80000001
    mov cr0, eax
    jmp dword 0x08:KERNEL_HI

align 8
gdt:
    dq 0
    dq 0x00AF9A000000FFFF
    dq 0x00CF92000000FFFF
    dq 0x00CF9A000000FFFF
    dq 0x00009A000000FFFF
gdt_ptr:
    dw 39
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
wantbpp: db 32
limitw: dw 3840
limith: dw 2160
round: db 0
e820_cnt: dd 0
cur_lba: dd 0
base: dd 0
unit: dw 512
cur_dest: dd 0
left: dw 0
chunk: dw 0
nbytes: dd 0
dest_lin: dd 0
buf_off: dw 0
buf_seg: dw 0
lba: dd 0
chs_sec: db 0
chs_cyl: dd 0
hexd: db '0123456789ABCDEF'
msg_boot: db 'WenFan OS bootloader (c) 2026 WenFan_wfcc', 13, 10, 0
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
msg_rbad: db 'RAMDISK FAIL', 13, 10, 0
times 4096-($-$$) db 0
