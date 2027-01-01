; wfOS 演示用 Win32 程序（PE32）：调用 kernel32!WriteFile / ExitProcess
BITS 32
ORG 0x401000
start:
    push 0
    push written
    push msg_len
    push msg
    push 1
    call dword [0x402040]
    push 7
    call dword [0x402044]
    jmp $
msg: db 'Hello from a real Win32 PE running on wfOS x64', 13, 10
     db 'kernel32!WriteFile -> 32-bit thunk -> wfOS syscall', 13, 10, 0
msg_len equ $ - msg - 1
written: dd 0
