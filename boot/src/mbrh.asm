; wfOS x64 混合 MBR：从分区2读出 El Torito 镜像基址，加载其 stage2 并跳转
; 版权所有 (c) 2026 WenFan_wfcc
BITS 16
ORG 0x7C00
jmp short start
nop
db 'WFOSHYBR'
start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti
    mov [drive], dl
    mov ebp, [0x7C00 + 0x1CE + 8]
    test ebp, ebp
    jz err
    mov [0x4FF0], ebp
    mov eax, ebp
    inc eax
    mov bx, 0x0600
    mov cx, 8
.next:
    call read_one
    jc err
    inc eax
    add bx, 512
    loop .next
    mov dl, [drive]
    jmp 0x0000:0x0600
err:
    mov si, msg
    call puts
    jmp $
puts:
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
read_one:
    pusha
    mov [buf_off], bx
    mov [lba], eax
    mov word [cnt], 1
    mov ax, es
    mov [buf_seg], ax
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
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov eax, [lba]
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
    shr eax, 8
    and al, 0x03
    shl al, 6
    or cl, al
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
dap: db 0x10, 0
cnt: dw 0
buf_off: dw 0
buf_seg: dw 0
lba: dq 0
drive: db 0
msg: db 'wfOS x64: disk read error', 13, 10, 0
times 446-($-$$) db 0
