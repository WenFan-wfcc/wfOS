// 文凡 OS x64 · AHCI(SATA) 驱动：PCI 枚举 + IDENTIFY + DMA 单扇区读写
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::ata::{Disk, Kind};
use core::arch::asm;

fn outl(p: u16, v: u32) {
    unsafe { asm!("out dx, eax", in("dx") p, in("eax") v, options(nostack, preserves_flags)) }
}

fn inl(p: u16) -> u32 {
    let v: u32;
    unsafe { asm!("in eax, dx", out("eax") v, in("dx") p, options(nostack, preserves_flags)) }
    v
}

fn pr(bus: u32, dev: u32, f: u32, off: u32) -> u32 {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (f << 8) | (off & 0xFC);
    unsafe {
        outl(0xCF8, a);
        inl(0xCFC)
    }
}

fn pw(bus: u32, dev: u32, f: u32, off: u32, v: u32) {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (f << 8) | (off & 0xFC);
    unsafe {
        outl(0xCF8, a);
        outl(0xCFC, v);
    }
}

fn rd(p: u32) -> u32 {
    unsafe { core::ptr::read_volatile(p as *const u32) }
}

fn wr(p: u32, v: u32) {
    unsafe { core::ptr::write_volatile(p as *mut u32, v) }
}

#[repr(align(1024))]
struct A1k([u8; 1024]);
static mut CLB: A1k = A1k([0; 1024]);
#[repr(align(256))]
struct A256([u8; 256]);
static mut FIS: A256 = A256([0; 256]);
static mut CT: A256 = A256([0; 256]);
#[repr(align(512))]
struct A512([u8; 512]);
static mut DMA: A512 = A512([0; 512]);

fn clb() -> u32 {
    (&raw const CLB) as u32
}
fn fisb() -> u32 {
    (&raw const FIS) as u32
}
fn ctb() -> u32 {
    (&raw const CT) as u32
}
fn dma() -> u32 {
    (&raw mut DMA) as u32
}

fn find() -> Option<(u32, u32, u32)> {
    let mut bus = 0u32;
    while bus < 16 {
        let mut dev = 0u32;
        while dev < 32 {
            let id = pr(bus, dev, 0, 0);
            if id & 0xFFFF == 0xFFFF {
                dev += 1;
                continue;
            }
            let cls = pr(bus, dev, 0, 0x08);
            let class = (cls >> 24) & 0xFF;
            let sub = (cls >> 16) & 0xFF;
            let pi = (cls >> 8) & 0xFF;
            if class == 0x01 && sub == 0x06 && pi == 0x01 {
                let bar = pr(bus, dev, 0, 0x24);
                if bar & 1 != 0 {
                    dev += 1;
                    continue;
                }
                let mut abar = bar & !0xF;
                if bar & 0x4 != 0 {
                    let hi = pr(bus, dev, 0, 0x28);
                    if hi != 0 {
                        dev += 1;
                        continue;
                    }
                }
                if abar == 0 {
                    dev += 1;
                    continue;
                }
                let c = pr(bus, dev, 0, 0x04);
                pw(bus, dev, 0, 0x04, c | 0x6);
                abar |= 0;
                return Some((abar, bus, dev));
            }
            dev += 1;
        }
        bus += 1;
    }
    None
}

fn port_base(abar: u32, i: u32) -> u32 {
    abar + 0x100 + i * 0x80
}

fn slot(abar: u32) -> Option<u32> {
    let pi = rd(abar + 0x0C);
    let mut i = 0u32;
    while i < 32 {
        if pi >> i & 1 != 0 {
            let b = port_base(abar, i);
            let ssts = rd(b + 0x28);
            let det = ssts & 0xF;
            let ipm = (ssts >> 8) & 0xF;
            let sig = rd(b + 0x24);
            if det == 3 && ipm == 1 && sig == 0x101 {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

fn prep(abar: u32, i: u32) {
    let b = port_base(abar, i);
    let ex = rd(abar + 0x04);
    if ex & (1 << 31) == 0 {
        wr(abar + 0x04, ex | (1 << 31));
    }
    let mut cmd = rd(b + 0x18);
    if cmd & 1 != 0 {
        wr(b + 0x18, cmd & !1);
        let mut t = 0u32;
        while rd(b + 0x18) & (1 << 15) != 0 && t < 5_000_000 {
            t += 1;
        }
    }
    cmd = rd(b + 0x18);
    wr(b + 0x18, cmd | (1 << 4));
    wr(b + 0x00, clb());
    wr(b + 0x04, 0);
    wr(b + 0x08, fisb());
    wr(b + 0x0C, 0);
    wr(b + 0x10, 0xFFFF_FFFF);
    wr(b + 0x30, 0xFFFF_FFFF);
    let c2 = rd(b + 0x18);
    wr(b + 0x18, c2 | 1);
    unsafe {
        core::ptr::write_bytes(clb() as *mut u8, 0, 1024);
        core::ptr::write_bytes(fisb() as *mut u8, 0, 256);
        core::ptr::write_bytes(ctb() as *mut u8, 0, 256);
        core::ptr::write_bytes(dma() as *mut u8, 0, 512);
    }
}

fn issue(abar: u32, i: u32, cmd: u8, l48: bool, lba: u64, cnt: u16, write: bool) -> bool {
    let b = port_base(abar, i);
    wr(b + 0x10, 0xFFFF_FFFF);
    wr(b + 0x30, 0xFFFF_FFFF);
    let c = ctb() as *mut u8;
    unsafe {
        core::ptr::write_bytes(c, 0, 256);
    }
    let f = |o: usize, v: u8| unsafe { *c.add(o) = v };
    f(0, 0x27);
    f(1, 0x80);
    f(2, cmd);
    f(3, 0);
    f(4, lba as u8);
    f(5, (lba >> 8) as u8);
    f(6, (lba >> 16) as u8);
    f(7, if l48 { 0x40 } else { 0xE0 | (((lba >> 24) & 0x0F) as u8) });
    f(8, (lba >> 24) as u8);
    f(9, (lba >> 32) as u8);
    f(10, (lba >> 40) as u8);
    f(11, 0);
    f(12, cnt as u8);
    f(13, (cnt >> 8) as u8);
    f(14, 0);
    f(15, 0);
    if cmd != 0xE7 {
        let p = unsafe { (c.add(128) as *mut u32).add(0) };
        unsafe {
            core::ptr::write_volatile(p, dma());
            core::ptr::write_volatile(p.add(1), 0);
            core::ptr::write_volatile(p.add(2), 0);
            core::ptr::write_volatile(p.add(3), 0x8000_0000 | ((cnt as u32) * 512 - 1));
        }
    }
    let h = clb() as *mut u32;
    let prdtl = if cmd == 0xE7 { 0 } else { 1 };
    unsafe {
        core::ptr::write_volatile(h, 5 | ((write as u32) << 6) | (prdtl << 16));
        core::ptr::write_volatile(h.add(1), 0);
        core::ptr::write_volatile(h.add(2), ctb());
        core::ptr::write_volatile(h.add(3), 0);
    }
    wr(b + 0x38, 1);
    let mut n = 0u32;
    while n < 40_000_000 {
        if rd(b + 0x38) & 1 == 0 {
            let is = rd(b + 0x10);
            if is & (1 << 30) != 0 || rd(b + 0x20) & 1 != 0 {
                return false;
            }
            return true;
        }
        n += 1;
    }
    false
}

fn log(m: &str, v: u32) {
    crate::console::puts("[ahci] ");
    crate::console::puts(m);
    crate::console::puts("=0x");
    unsafe {
        crate::put_hex(v as u64);
    }
    crate::console::puts("\n");
}

pub fn probe() -> Option<Disk> {
    let (abar, bus, dev) = match find() {
        Some(x) => x,
        None => {
            crate::console::puts("[ahci] no controller\n");
            return None;
        }
    };
    let i = match slot(abar) {
        Some(x) => x,
        None => {
            crate::console::puts("[ahci] no active port\n");
            return None;
        }
    };
    log("abar", abar);
    log("port", i);
    prep(abar, i);
    if !issue(abar, i, 0xEC, false, 0, 1, false) {
        crate::console::puts("[ahci] identify failed\n");
        return None;
    }
    let w = dma() as *const u16;
    let mut iw = [0u16; 256];
    let mut k = 0;
    while k < 256 {
        iw[k] = unsafe { core::ptr::read_volatile(w.add(k)) };
        k += 1;
    }
    log("id0", iw[0] as u32);
    if iw[0] == 0 || iw[0] == 0xFFFF {
        crate::console::puts("[ahci] bad identify data\n");
        return None;
    }
    let lba48 = iw[83] & (1 << 10) != 0;
    let mut sectors = (iw[60] as u64) | ((iw[61] as u64) << 16);
    if lba48 {
        let s = (iw[100] as u64)
            | ((iw[101] as u64) << 16)
            | ((iw[102] as u64) << 32)
            | ((iw[103] as u64) << 48);
        if s > 0 {
            sectors = s;
        }
    }
    log("sectors_lo", (sectors & 0xFFFF_FFFF) as u32);
    if sectors == 0 {
        crate::console::puts("[ahci] zero capacity\n");
        return None;
    }
    crate::pci::mark_bound(bus as u8, dev as u8, 0, crate::pci::DRV_AHCI);
    let mut model = [0u8; 40];
    let mut j = 0;
    while j < 20 {
        model[j * 2] = (iw[27 + j] >> 8) as u8;
        model[j * 2 + 1] = (iw[27 + j] & 0xFF) as u8;
        j += 1;
    }
    Some(Disk { sectors, lba48, model, kind: Kind::Sata, abar, port: i })
}

pub fn read(d: &Disk, lba: u64, buf: &mut [u8; 512]) -> bool {
    let l48 = d.lba48 && lba > 0x0FFF_FFFF;
    if !issue(d.abar, d.port, if d.lba48 { 0x25 } else { 0x20 }, l48, lba, 1, false) {
        return false;
    }
    let p = dma() as *const u8;
    let mut i = 0;
    while i < 512 {
        buf[i] = unsafe { core::ptr::read_volatile(p.add(i)) };
        i += 1;
    }
    true
}

pub fn write(d: &Disk, lba: u64, buf: &[u8; 512]) -> bool {
    let l48 = d.lba48 && lba > 0x0FFF_FFFF;
    let p = dma() as *mut u8;
    let mut i = 0;
    while i < 512 {
        unsafe { core::ptr::write_volatile(p.add(i), buf[i]) };
        i += 1;
    }
    if !issue(d.abar, d.port, if d.lba48 { 0x35 } else { 0x30 }, l48, lba, 1, true) {
        return false;
    }
    let _ = issue(d.abar, d.port, 0xE7, false, 0, 0, true);
    true
}
