.section .text.entry, "ax"
.global _start
.extern __bss_start
.extern __bss_end
.extern kmain
.extern sys_dispatch
.extern wf_fault_stop
_start:
    mov al, 'S'
    mov dx, 0x3F8
    out dx, al
    cli
    cld
    mov rax, cr0
    and rax, -13
    or rax, 2
    mov cr0, rax
    mov rax, cr4
    or rax, 0x600
    mov cr4, rax
    mov rsp, 0x1800000
    xor rbp, rbp
    mov rdi, offset __bss_start
    mov rcx, offset __bss_end
    sub rcx, rdi
    shr rcx, 3
    xor rax, rax
    rep stosq
    mov al, 'Z'
    mov dx, 0x3F8
    out dx, al
    xor rdi, rdi
    mov rdi, 0x5000
    call kmain
1:  cli
    hlt
    jmp 1b

.global isr_timer_stub
isr_timer_stub:
    push rax
    inc qword ptr [rip + TICKS]
    mov al, 0x20
    out 0x20, al
    pop rax
    iretq

.global isr_irq_stub
isr_irq_stub:
    push rax
    push rcx
    push rdx
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    call hda_irq_handler
    mov al, 0x20
    out 0xA0, al
    out 0x20, al
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rdx
    pop rcx
    pop rax
    iretq

.global isr_syscall_stub
isr_syscall_stub:
    push r15
    push r14
    push r13
    push r12
    push rbp
    push rbx
    push r9
    push r8
    push r10
    push rdx
    push rsi
    push rdi
    push rax
    mov rdi, rsp
    call sys_dispatch
    mov [rsp], rax
    pop rax
    pop rdi
    pop rsi
    pop rdx
    pop r10
    pop r8
    pop r9
    pop rbx
    pop rbp
    pop r12
    pop r13
    pop r14
    pop r15
    iretq

.global isr_fault_stub
isr_fault_stub:
    cli
    push rax
    mov rax, [rsp + 24]
    and eax, 3
    cmp eax, 3
    pop rax
    je .user
    push rax
    mov al, 'F'
    mov dx, 0x3F8
    out dx, al
    pop rax
    mov rsp, 0x1800000
    xor rbp, rbp
    call wf_fault_stop
2:  hlt
    jmp 2b
.user:
    push rax
    mov al, 'U'
    mov dx, 0x3F8
    out dx, al
    pop rax
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov rsp, [rip + SAVED_KSP]
    mov rcx, [rip + SAVED_OLD]
    mov [rip + SAVED_KSP], rcx
    ret

.global wf_run_user
wf_run_user:
    mov rax, [rip + SAVED_KSP]
    mov [rip + SAVED_OLD], rax
    mov [rip + SAVED_KSP], rsp
    mov ax, 0x23
    mov ds, ax
    mov es, ax
    push 0x23
    push rsi
    push 0x202
    push 0x1B
    push rdi
    iretq

.global wf_user_exit_to_kernel
wf_user_exit_to_kernel:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov rsp, [rip + SAVED_KSP]
    mov rcx, [rip + SAVED_OLD]
    mov [rip + SAVED_KSP], rcx
    ret

.global isr_syscall32_stub
isr_syscall32_stub:
    push rax
    push rcx
    push rdx
    push rsi
    push rdi
    push rbx
    push rbp
    push r12
    push r13
    mov rdi, [rsp + 64]
    mov rsi, [rsp + 56]
    mov rdx, [rsp + 48]
    mov rcx, [rsp + 40]
    mov r8, [rsp + 32]
    call sys32_dispatch
    mov [rsp + 64], rax
    pop r13
    pop r12
    pop rbp
    pop rbx
    pop rdi
    pop rsi
    pop rdx
    pop rcx
    pop rax
    iretq

.global wf_run_user32
wf_run_user32:
    mov rax, [rip + SAVED_KSP]
    mov [rip + SAVED_OLD], rax
    mov [rip + SAVED_KSP], rsp
    push 0x43
    push rsi
    push 0x202
    push 0x3B
    push rdi
    iretq
