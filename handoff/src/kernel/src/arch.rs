// wfOS x64 内核 · 架构层（IO/GDT/TSS/IDT/PIC/PIT/上下文切换）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use core::arch::asm;

pub const KCODE: u16 = 0x08;
pub const KDATA: u16 = 0x10;
pub const UCODE: u16 = 0x1B;
pub const UDATA: u16 = 0x23;
pub const UCODE32: u16 = 0x3B;
pub const UDATA32: u16 = 0x43;

#[inline]
pub unsafe fn outb(port: u16, val: u8) {
    asm!("out dx, al", in("dx") port, in("al") val, options(nomem, nostack, preserves_flags));
}

#[inline]
pub unsafe fn inb(port: u16) -> u8 {
    let v: u8;
    asm!("in al, dx", out("al") v, in("dx") port, options(nomem, nostack, preserves_flags));
    v
}

pub unsafe fn serial_init() {
    outb(0x3F9, 0);
    outb(0x3FB, 0x80);
    outb(0x3F8, 1);
    outb(0x3F9, 0);
    outb(0x3FB, 3);
    outb(0x3FA, 0xC7);
    outb(0x3FC, 0x03);
}

pub fn serial_putc(c: u8) {
    unsafe {
        while inb(0x3FD) & 0x20 == 0 {}
        outb(0x3F8, c);
    }
}

#[no_mangle]
pub static mut TICKS: u64 = 0;

#[no_mangle]
pub static mut SAVED_KSP: u64 = 0;
#[no_mangle]
pub static mut SAVED_OLD: u64 = 0;

#[repr(C, packed)]
struct DescrPtr {
    limit: u16,
    base: u64,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
pub struct Tss {
    _r0: u32,
    pub rsp0: u64,
    _r1: u64,
    _r2: u64,
    _r3: u64,
    _ist: [u64; 7],
    _r4: u64,
    _iomap: u16,
}

static mut GDT: [u64; 10] = [0; 10];
pub static mut TSS: Tss = Tss {
    _r0: 0,
    rsp0: 0,
    _r1: 0,
    _r2: 0,
    _r3: 0,
    _ist: [0; 7],
    _r4: 0,
    _iomap: 0,
};

static mut IDT: [[u8; 16]; 256] = [[0; 16]; 256];

pub const KSTACK_TOP: u64 = 0x0180_0000;
pub const ENTRY_STACK_TOP: u64 = 0x0182_0000;
pub const IRQ_STACK_TOP: u64 = 0x0184_0000;
pub const COMPAT_STACK_TOP: u64 = 0x0188_0000;
pub const KSTACK_BASE: u64 = 0x0178_0000;

extern "C" {
    fn isr_timer_stub();
    fn isr_irq_stub();
    fn isr_syscall_stub();
    fn isr_fault_stub();
    fn isr_syscall32_stub();
    pub fn wf_run_user(entry: u64, stack: u64);
    pub fn wf_run_user32(entry: u64, stack: u64);
    pub fn wf_user_exit_to_kernel() -> !;
}

unsafe fn set_gate(n: usize, handler: u64, dpl: u8) {
    let e = &mut IDT[n];
    e[0..2].copy_from_slice(&(handler as u16).to_le_bytes());
    e[2..4].copy_from_slice(&KCODE.to_le_bytes());
    e[4] = 0;
    e[5] = 0x8E | (dpl << 5);
    e[6..8].copy_from_slice(&((handler >> 16) as u16).to_le_bytes());
    e[8..12].copy_from_slice(&((handler >> 32) as u32).to_le_bytes());
    e[12..16].copy_from_slice(&0u32.to_le_bytes());
}

pub unsafe fn init() {
    GDT[1] = 0x00AF_9A00_0000_FFFF;
    GDT[2] = 0x00CF_9200_0000_FFFF;
    GDT[3] = 0x00AF_FA00_0000_FFFF;
    GDT[4] = 0x00CF_F200_0000_FFFF;
    TSS.rsp0 = ENTRY_STACK_TOP;
    let tss_base = &raw const TSS as u64;
    let tss_lim = (core::mem::size_of::<Tss>() - 1) as u64;
    let low = (tss_lim & 0xFFFF) | ((tss_base & 0xFFFFFF) << 16) | (0x89u64 << 40)
        | (((tss_lim >> 16) & 0xF) << 48) | (((tss_base >> 24) & 0xFF) << 56);
    GDT[5] = low;
    GDT[6] = tss_base >> 32;
    GDT[7] = 0x00CF_FA00_0000_FFFF;
    GDT[8] = 0x00CF_F200_0000_FFFF;
    let gp = DescrPtr { limit: 10 * 8 - 1, base: &raw const GDT as u64 };
    asm!("lgdt [{}]", in(reg) &gp, options(nostack));
    asm!("mov ax, 0x10", "mov ds, ax", "mov es, ax", "mov ss, ax", "mov fs, ax", "mov gs, ax", out("ax") _);
    asm!("mov ax, 0x28", "ltr ax", out("ax") _);

    set_gate(0x20, isr_timer_stub as u64, 0);
    set_gate(0x40, isr_syscall_stub as u64, 3);
    for v in [0x08usize, 0x0D, 0x0E, 0x0F, 0x11, 0x12, 0x13, 0x14, 0x18, 0x19, 0x1A, 0x1B, 0x1D] {
        set_gate(v, isr_fault_stub as u64, 0);
    }
    let ip = DescrPtr { limit: 256 * 16 - 1, base: &raw const IDT as u64 };
    asm!("lidt [{}]", in(reg) &ip, options(nostack));

    // PIC 重映射到 0x20/0x28
    outb(0x20, 0x11);
    outb(0xA0, 0x11);
    outb(0x21, 0x20);
    outb(0xA1, 0x28);
    outb(0x21, 0x04);
    outb(0xA1, 0x02);
    outb(0x21, 0x01);
    outb(0xA1, 0x01);
    outb(0x21, 0xFE);
    outb(0xA1, 0xFF);

    // 启用 SSE（x86-64 ABI 必需）
    asm!("mov rax, cr0", "and rax, -13", "or rax, 2", "mov cr0, rax", out("rax") _);
    asm!("mov rax, cr4", "or rax, 0x600", "mov cr4, rax", out("rax") _);

    // PIT 100Hz
    let div: u16 = (1193182u32 / 100) as u16;
    outb(0x43, 0x36);
    outb(0x40, (div & 0xFF) as u8);
    outb(0x40, (div >> 8) as u8);
    asm!("sti", options(nomem, nostack));
}

/// 为 HDA PCI 中断线安装向量并解除 PIC 屏蔽（IRQ<8 主片，IRQ>=8 从片并开放级联 IRQ2）。
pub fn enable_irq_line(irq: u8) {
    unsafe {
        if irq < 8 {
            set_gate(0x20 + irq as usize, isr_irq_stub as u64, 0);
            let m = inb(0x21);
            outb(0x21, m & !(1u8 << irq) & !(1u8 << 2));
        } else if irq < 16 {
            set_gate(0x20 + irq as usize, isr_irq_stub as u64, 0);
            let mm = inb(0x21);
            outb(0x21, mm & !(1u8 << 2));
            let ms = inb(0xA1);
            outb(0xA1, ms & !(1u8 << (irq - 8)));
        }
    }
}

pub unsafe fn compat_enter() {
    set_gate(0x40, isr_syscall32_stub as u64, 3);
    TSS.rsp0 = COMPAT_STACK_TOP;
}

pub unsafe fn compat_leave() {
    TSS.rsp0 = ENTRY_STACK_TOP;
    set_gate(0x20, isr_timer_stub as u64, 0);
    set_gate(0x40, isr_syscall_stub as u64, 3);
}

pub fn wait_ticks(n: u64) {
    let start = unsafe { core::ptr::read_volatile(&raw const TICKS) };
    while unsafe { core::ptr::read_volatile(&raw const TICKS) } < start + n {
        unsafe { asm!("hlt") };
    }
}
