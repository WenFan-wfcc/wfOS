// wfOS x64 · ACPI 表发现（驱动框架 v0 的硬件描述层起点）
// 扫描 RSDP（EBDA / 0xE0000–0xFFFFF），校验后解析 RSDT/XSDT，统计 FADT/MADT/HPET/MCFG 并读出 MADT 的 LAPIC/IOAPIC/中断覆盖。
// 仅做表发现与统计；尚未实现 AML 解释器、ACPI 命名空间、电源管理或 IRQ 路由。
use core::ptr::read_unaligned;

unsafe fn r8(a: u64) -> u8 {
    read_unaligned(a as *const u8)
}
unsafe fn r16(a: u64) -> u16 {
    read_unaligned(a as *const u16)
}
unsafe fn r32(a: u64) -> u32 {
    read_unaligned(a as *const u32)
}
unsafe fn r64(a: u64) -> u64 {
    read_unaligned(a as *const u64)
}

static mut DONE: bool = false;
static mut TABLES: usize = 0;
static mut XSDT: bool = false;
static mut LAPIC: usize = 0;
static mut IOAPIC: usize = 0;
static mut ISO: usize = 0;
static mut HPET: bool = false;
static mut MCFG: bool = false;
static mut FADT: bool = false;
static mut IOAPIC_ADDR: u32 = 0;
static mut HINT: u64 = 0;

pub fn set_hint(a: u64) {
    unsafe { HINT = a };
}

fn rsdp_ok(p: u64) -> bool {
    if p == 0 || p >= 0x1_0000_0000 || unsafe { r64(p) } != 0x2052_5450_2044_5352_u64 {
        return false;
    }
    let len = if unsafe { r8(p + 15) } >= 2 {
        let l = unsafe { r32(p + 20) } as usize;
        if l >= 36 { l } else { 20 }
    } else {
        20
    };
    csum(p, len)
}

fn csum(base: u64, len: usize) -> bool {
    if len == 0 || len > 0x10_0000 {
        return false;
    }
    let mut s = 0u8;
    let mut i = 0;
    while i < len {
        s = s.wrapping_add(unsafe { r8(base + i as u64) });
        i += 1;
    }
    s == 0
}

fn find_in(a: u64, b: u64) -> Option<u64> {
    let mut p = (a + 15) & !15;
    while p + 20 <= b {
        if unsafe { r64(p) } == 0x2052_5450_2044_5352_u64 {
            // 上式为 "RSD PTR " 的小端 u64 值
            let len = if unsafe { r8(p + 15) } >= 2 {
                let l = unsafe { r32(p + 20) } as usize;
                if l >= 36 { l } else { 20 }
            } else {
                20
            };
            if csum(p, len) {
                return Some(p);
            }
        }
        p += 16;
    }
    None
}

fn find_rsdp() -> Option<u64> {
    let ebda = (unsafe { r16(0x40E) } as u64) << 4;
    if ebda >= 0x400 && ebda < 0xA0000 {
        if let Some(a) = find_in(ebda, ebda + 1024) {
            return Some(a);
        }
    }
    find_in(0xE0000, 0x100000)
}

fn parse_madt(madt: u64) {
    let n = unsafe { r32(madt + 4) } as usize;
    if n < 44 || n > 0x10_0000 {
        return;
    }
    let end = madt + n as u64;
    let mut p = madt + 44;
    while p + 2 <= end {
        let t = unsafe { r8(p) };
        let l = unsafe { r8(p + 1) } as usize;
        if l < 2 || p + l as u64 > end {
            break;
        }
        match t {
            0 => unsafe { LAPIC += 1 },
            1 => {
                if l >= 12 {
                    unsafe {
                        IOAPIC += 1;
                        if IOAPIC == 1 {
                            IOAPIC_ADDR = r32(p + 4);
                        }
                    }
                }
            }
            2 => {
                if l >= 10 {
                    unsafe { ISO += 1 };
                }
            }
            _ => {}
        }
        p += l as u64;
    }
}

pub fn init() -> usize {
    unsafe {
        if DONE {
            return TABLES;
        }
        DONE = true;
        let hinted = HINT;
        let rsdp = if rsdp_ok(hinted) {
            hinted
        } else {
            match find_rsdp() {
            Some(a) => a,
            None => {
                TABLES = 0;
                return 0;
            }
            }
        };
        let rev = r8(rsdp + 15);
        let xroot = if rev >= 2 { r64(rsdp + 24) } else { 0 };
        let rroot = r32(rsdp + 16) as u64;
        let (root, esz) = if xroot != 0 {
            XSDT = true;
            (xroot, 8u64)
        } else {
            XSDT = false;
            (rroot, 4u64)
        };
        if root == 0 {
            return 0;
        }
        let rlen = r32(root + 4) as usize;
        if rlen < 36 || !csum(root, rlen) {
            return TABLES;
        }
        let n = (rlen - 36) / esz as usize;
        let mut i = 0usize;
        while i < n && TABLES < 24 {
            let e = if esz == 8 {
                r64(root + 36 + (i as u64) * 8)
            } else {
                r32(root + 36 + (i as u64) * 4) as u64
            };
            if e != 0 {
                let tl = r32(e + 4) as usize;
                if tl >= 36 && csum(e, tl) {
                    let sig = [
                        r8(e),
                        r8(e + 1),
                        r8(e + 2),
                        r8(e + 3),
                    ];
                    TABLES += 1;
                    if &sig == b"APIC" {
                        parse_madt(e);
                    } else if &sig == b"HPET" {
                        HPET = true;
                    } else if &sig == b"MCFG" {
                        MCFG = true;
                    } else if &sig == b"FACP" {
                        FADT = true;
                    }
                }
            }
            i += 1;
        }
        TABLES
    }
}

pub fn tables() -> usize {
    init();
    unsafe { TABLES }
}
pub fn xsdt() -> bool {
    init();
    unsafe { XSDT }
}
pub fn lapic() -> usize {
    init();
    unsafe { LAPIC }
}
pub fn ioapic() -> usize {
    init();
    unsafe { IOAPIC }
}
pub fn iso() -> usize {
    init();
    unsafe { ISO }
}
pub fn has_hpet() -> bool {
    init();
    unsafe { HPET }
}
pub fn has_mcfg() -> bool {
    init();
    unsafe { MCFG }
}
pub fn has_fadt() -> bool {
    init();
    unsafe { FADT }
}
pub fn ioapic_addr() -> u32 {
    init();
    unsafe { IOAPIC_ADDR }
}
