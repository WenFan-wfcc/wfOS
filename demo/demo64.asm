; wfOS x64 演示用 Win64 程序（PE32+）：调用 kernel32!WriteFile / ExitProcess
BITS 64
ORG 0x8000101000
start:
    sub rsp, 0x28
    mov ecx, 1
    lea rdx, [rel msg]
    mov r8d, msg_len
    xor r9d, r9d
    mov qword [rsp+0x20], 0
    mov rax, 0x8000102040
    mov rax, [rax]
    call rax
    add rsp, 0x28
    mov ecx, 0
    mov rax, 0x8000102048
    mov rax, [rax]
    call rax
    jmp $
msg: db 'Hello from a real Win64 PE running on wfOS x64', 13, 10
     db 'kernel32!WriteFile -> wfOS syscall -> console', 13, 10, 0
msg_len equ $ - msg - 1
