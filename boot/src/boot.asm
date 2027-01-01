; wfOS x64 引导：MBR + stage2（16 位 → VBE → 载内核 → 长模式）
; 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
BITS 16
ORG 0x7C00

jmp short mbr_start
nop
db 'WFS64BOO'
mbr_start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti
    mov [boot_drive], dl
    mov eax, 1
    mov cx, 8
    mov bx, 0x0600
    call mbr_read
    jc mbr_err
    mov dl, [boot_drive]
    jmp 0x0000:0x0600
mbr_err:
    mov si, msg_disk
    call mbr_puts
    jmp $
msg_disk: db 'wfOS: disk read error', 13, 10, 0
boot_drive: db 0
mbr_dap: db 0x10, 0
mbr_cnt: dw 0
mbr_off: dw 0
mbr_seg: dw 0
mbr_lba: dq 0
mbr_read:
    pusha
    mov [mbr_lba], eax
    mov [mbr_cnt], cx
    mov [mbr_off], bx
    xor ax, ax
    mov [mbr_seg], ax
    mov si, mbr_dap
    mov dl, [boot_drive]
    mov ah, 0x42
    int 0x13
    popa
    ret
mbr_puts:
    pusha
.l:
    lodsb
    test al, al
    jz .d
    mov ah, 0x0E
    mov bx, 0x0007
    int 0x10
    jmp .l
.d:
    popa
    ret
times 446-($-$$) db 0
times 64 db 0
dw 0xAA55

; ================= stage2 =================
STAGE2 equ 0x0600
ORG STAGE2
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
    mov dword [0x9000], 0x32454256
    mov ax, 0x4F00
    mov di, 0x9000
    int 0x10
    cmp ax, 0x004F
    jne .fail
    mov si, [0x900E]
    mov ax, [0x9010]
    mov fs, ax
    mov bx, si
.scan:
    mov cx, [fs:bx]
    cmp cx, 0xFFFF
    je .fail
    add bx, 2
    mov ax, 0x4F01
    mov di, 0x9200
    int 0x10
    cmp ax, 0x004F
    jne .scan
    mov dx, [0x9200]
    test dx, 0x0001
    jz .scan
    test dx, 0x0010
    jz .scan
    test dx, 0x0080
    jz .scan
    cmp byte [0x921B], 32
    jne .scan
    mov ax, [0x9214]
    mov dx, [0x9216]
    cmp ax, 1024
    jne .try800
    cmp dx, 768
    jne .try800
    jmp .set
.try800:
    cmp ax, 800
    jne .try640
    cmp dx, 600
    jne .try640
    jmp .set
.try640:
    cmp ax, 640
    jne .scan
    cmp dx, 480
    jne .scan
.set:
    mov ax, 0x4F02
    mov bx, cx
    or bx, 0x4000
    int 0x10
    cmp ax, 0x004F
    jne .fail
    mov eax, [0x9228]
    test eax, eax
    jz .fail
    mov [0x7004], eax
    movzx eax, word [0x9212]
    mov [0x7014], eax
    movzx eax, word [0x9214]
    mov [0x7008], eax
    movzx eax, word [0x9216]
    mov [0x700C], eax
    movzx eax, byte [0x921B]
    mov [0x7010], eax
    mov si, msg_vbe
    call puts
    mov eax, [0x7004]
    call puthex32
    mov si, msg_mul
    call puts
    mov eax, [0x7014]
    call puthex32
    mov si, msg_x
    call puts
    mov eax, [0x7008]
    call puthex32
    mov si, msg_crlf
    call puts
    ret
.fail:
    mov si, msg_novbe
    call puts
    jmp $

load_image:
    mov dword [0x7000], 0x34464857
    mov eax, 9
    mov cx, 1
    mov bx, 0x8F00
    call read_sector
    jc .bad
    mov eax, [0x8F08]
    mov [klba], eax
    mov ax, [0x8F0C]
    mov [ksect], ax
    mov eax, [0x8F10]
    mov [rlba], eax
    mov ax, [0x8F14]
    mov [rsect], ax
    mov eax, [0x8F18]
    mov [0x7018], eax
    mov eax, [0x8F1C]
    mov [0x701C], eax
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
    mov ax, 0x1000
    xor bx, bx
    mov eax, [klba]
    mov cx, [ksect]
    call load_range
    mov ax, 0x2000
    xor bx, bx
    mov eax, [rlba]
    mov cx, [rsect]
    call load_range
    mov dword [0x7020], 0x200000
    ret
.bad:
    mov si, msg_hdr
    call puts
    jmp $

load_range:
    pusha
    mov [seg_cur], ax
    mov [off_cur], bx
    mov [dap_lba], eax
    mov [left], cx
.loop:
    mov cx, [left]
    test cx, cx
    jz .done
    cmp cx, 64
    jbe .chunk
    mov cx, 64
.chunk:
    mov [chunk], cx
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov [dap_cnt], cx
    mov ax, [off_cur]
    mov [dap_off], ax
    mov ax, [seg_cur]
    mov [dap_seg], ax
    mov si, dap
    mov dl, [drive]
    mov ah, 0x42
    int 0x13
    jc .err
    mov cx, [chunk]
    mov ax, [left]
    sub ax, cx
    mov [left], ax
    mov eax, [dap_lba]
    movzx edx, cx
    add eax, edx
    mov [dap_lba], eax
    mov ax, [seg_cur]
    mov dx, cx
    shl dx, 5
    add ax, dx
    mov [seg_cur], ax
    jmp .loop
.done:
    popa
    ret
.err:
    mov si, msg_disk
    call puts
    jmp $

build_paging:
    mov edi, 0x80000
    mov ecx, 0x6000/4
    xor eax, eax
    rep stosd
    mov dword [0x80000], 0x81003
    mov dword [0x81000], 0x82003
    mov dword [0x81008], 0x83003
    mov dword [0x81010], 0x84003
    mov dword [0x81018], 0x85003
    mov edi, 0x82000
    mov edx, 0
    mov ecx, 2048
.fill:
    mov eax, edx
    or eax, 0x83
    mov [edi], eax
    add edi, 8
    add edx, 0x200000
    loop .fill
    ret

enter_long:
    lgdt [gdt64_ptr]
    mov eax, cr4
    or eax, 0x20
    mov cr4, eax
    mov ecx, 0xC0000080
    rdmsr
    or eax, 0x100
    wrmsr
    mov eax, 0x80000
    mov cr3, eax
    mov eax, cr0
    or eax, 0x80000001
    mov cr0, eax
    jmp dword 0x08:0x10000

align 8
gdt64:
    dq 0
    dq 0x00AF9A000000FFFF
    dq 0x00CF92000000FFFF
gdt64_ptr:
    dw 23
    dd gdt64

read_sector:
    pusha
    mov [dap_lba], eax
    mov [dap_cnt], cx
    mov [dap_off], bx
    xor ax, ax
    mov [dap_seg], ax
    mov si, dap
    mov dl, [drive]
    mov ah, 0x42
    int 0x13
    popa
    ret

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
seg_cur: dw 0
off_cur: dw 0
left: dw 0
chunk: dw 0
hexd: db '0123456789ABCDEF'
msg_boot: db 'wfOS x64 bootloader 0.2 (c) 2026 WenFan_wfcc', 13, 10, 0
msg_vbe: db 'vbe fb=', 0
msg_mul: db ' pitch=', 0
msg_x: db ' res=', 0
msg_crlf: db 13, 10, 0
msg_novbe: db 'no linear framebuffer', 13, 10, 0
msg_kern: db 'kernel sectors=', 0
msg_ram: db ' ramdisk sectors=', 0
msg_lm: db 'enter long mode', 13, 10, 0
msg_hdr: db 'bad image header', 13, 10, 0
times 4096-($-$$) db 0
