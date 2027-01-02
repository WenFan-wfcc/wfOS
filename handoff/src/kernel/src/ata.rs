use core::arch::asm;

const P: u16 = 0x1F0;

unsafe fn outb(p: u16, v: u8) {
    asm!("out dx, al", in("dx") p, in("al") v, options(nomem, nostack));
}
unsafe fn inb(p: u16) -> u8 {
    let v: u8;
    asm!("in al, dx", in("dx") p, out("al") v, options(nomem, nostack));
    v
}
unsafe fn inw(p: u16) -> u16 {
    let v: u16;
    asm!("in ax, dx", in("dx") p, out("ax") v, options(nomem, nostack));
    v
}
unsafe fn outw(p: u16, v: u16) {
    asm!("out dx, ax", in("dx") p, in("ax") v, options(nomem, nostack));
}

const ST: u16 = P + 7;
const ERR: u8 = 0x01;
const DRQ: u8 = 0x08;
const BSY: u8 = 0x80;
const RDY: u8 = 0x40;

fn wait(bit: u8, want: bool, spin: u32) -> bool {
    let mut i = 0;
    while i < spin {
        let s = unsafe { inb(ST) };
        if s & BSY == 0 && ((s & bit != 0) == want) {
            return true;
        }
        i += 1;
    }
    false
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Ide,
    Sata,
    Nvme,
}

pub struct Disk {
    pub sectors: u64,
    pub lba48: bool,
    pub model: [u8; 40],
    pub kind: Kind,
    pub abar: u32,
    pub port: u32,
}

pub fn probe(master: bool) -> Option<Disk> {
    if let Some(d) = crate::nvme::probe() {
        return Some(d);
    }
    if let Some(d) = crate::ahci::probe() {
        return Some(d);
    }
    ide_probe(master)
}

pub fn ide_probe(master: bool) -> Option<Disk> {
    unsafe {
        let dv = if master { 0xA0 } else { 0xB0 };
        outb(P + 6, dv);
        for _ in 0..4 {
            inb(ST);
        }
        outb(P + 2, 0);
        outb(P + 3, 0);
        outb(P + 4, 0);
        outb(P + 5, 0);
        outb(P + 7, 0xEC);
        let s = inb(ST);
        if s == 0 {
            return None;
        }
        if !wait(RDY, true, 4000000) {
            return None;
        }
        outb(P + 7, 0xEC);
        if !wait(DRQ, true, 4000000) {
            return None;
        }
        let mut w = [0u16; 256];
        let mut i = 0;
        while i < 256 {
            w[i] = inw(P);
            i += 1;
        }
        if w[0] == 0 {
            return None;
        }
        let lba48 = w[83] & (1 << 10) != 0;
        let mut sectors = (w[60] as u64) | ((w[61] as u64) << 16);
        if lba48 {
            let s48 = (w[100] as u64) | ((w[101] as u64) << 16) | ((w[102] as u64) << 32) | ((w[103] as u64) << 48);
            if s48 > 0 {
                sectors = s48;
            }
        }
        let mut model = [0u8; 40];
        let mut j = 0;
        while j < 20 {
            model[j * 2] = (w[27 + j] >> 8) as u8;
            model[j * 2 + 1] = (w[27 + j] & 0xFF) as u8;
            j += 1;
        }
        if sectors == 0 {
            return None;
        }
        crate::pci::mark_class_bound(0x01, 0x01, crate::pci::DRV_IDE);
        Some(Disk { sectors, lba48, model, kind: Kind::Ide, abar: 0, port: 0 })
    }
}

pub fn read(d: &Disk, lba: u64, buf: &mut [u8; 512]) -> bool {
    if d.kind == Kind::Nvme {
        return crate::nvme::read(d, lba, buf);
    }
    if d.kind == Kind::Sata {
        return crate::ahci::read(d, lba, buf);
    }
    ide_read(d, lba, buf)
}

pub fn ide_read(d: &Disk, lba: u64, buf: &mut [u8; 512]) -> bool {
    unsafe {
        outb(P + 6, 0xE0 | ((d.lba48 && lba > 0x0FFFFFFF) as u8) << 6 | (((lba >> 24) & 0x0F) as u8));
        if !wait(RDY, true, 4000000) {
            return false;
        }
        let l48 = d.lba48 && lba > 0x0FFF_FFFF;
        if l48 {
            outb(P + 2, 0);
            outb(P + 3, (lba >> 24) as u8);
            outb(P + 4, (lba >> 32) as u8);
            outb(P + 5, (lba >> 40) as u8);
        }
        outb(P + 2, 1);
        outb(P + 3, lba as u8);
        outb(P + 4, (lba >> 8) as u8);
        outb(P + 5, (lba >> 16) as u8);
        outb(P + 7, if l48 { 0x24 } else { 0x20 });
        if !wait(DRQ, true, 8000000) {
            return false;
        }
        let mut i = 0;
        while i < 256 {
            let v = inw(P);
            buf[i * 2] = v as u8;
            buf[i * 2 + 1] = (v >> 8) as u8;
            i += 1;
        }
        true
    }
}

pub fn dbg(msg: &str, lba: u64, ok: bool) {
    crate::console::puts("[ata] ");
    crate::console::puts(msg);
    crate::console::puts(" lba=");
    crate::put_num(lba);
    crate::console::puts(" ok=");
    crate::put_num(ok as u64);
    crate::console::puts(" err=0x");
    unsafe {
        crate::put_hex(inb(P + 1) as u64);
    }
    crate::console::puts(" status=0x");
    unsafe {
        crate::put_hex(inb(P + 7) as u64);
    }
    crate::console::puts("\n");
}

pub fn write(d: &Disk, lba: u64, buf: &[u8; 512]) -> bool {
    if d.kind == Kind::Nvme {
        return crate::nvme::write(d, lba, buf);
    }
    if d.kind == Kind::Sata {
        return crate::ahci::write(d, lba, buf);
    }
    ide_write(d, lba, buf)
}

pub fn ide_write(d: &Disk, lba: u64, buf: &[u8; 512]) -> bool {
    let l48 = d.lba48 && lba > 0x0FFF_FFFF;
    unsafe {
        if !wait(RDY, true, 4000000) {
            return false;
        }
        outb(P + 6, 0xE0 | (((lba >> 24) & 0x0F) as u8));
        if l48 {
            outb(P + 2, 0);
            outb(P + 3, (lba >> 24) as u8);
            outb(P + 4, (lba >> 32) as u8);
            outb(P + 5, (lba >> 40) as u8);
        }
        outb(P + 2, 1);
        outb(P + 3, lba as u8);
        outb(P + 4, (lba >> 8) as u8);
        outb(P + 5, (lba >> 16) as u8);
        outb(P + 7, if l48 { 0x34 } else { 0x30 });
        if !wait(DRQ, true, 8000000) {
            return false;
        }
        let mut i = 0;
        while i < 256 {
            let v = (buf[i * 2] as u16) | ((buf[i * 2 + 1] as u16) << 8);
            outw(P, v);
            i += 1;
        }
        wait(RDY, true, 8000000)
    }
}

pub struct Part {
    pub start: u64,
    pub len: u64,
    pub ty: u8,
}

pub struct Layout {
    pub parts: [Option<Part>; 4],
    pub free: [(u64, u64); 4],
    pub nfree: usize,
}

pub fn layout(d: &Disk) -> Layout {
    let mut lay = Layout { parts: [None, None, None, None], free: [(0, 0); 4], nfree: 0 };
    let mut mbr = [0u8; 512];
    if !read(d, 0, &mut mbr) || mbr[510] != 0x55 || mbr[511] != 0xAA || d.sectors < 4096 {
        if d.sectors > 2048 {
            lay.free[0] = (1, d.sectors - 1);
            lay.nfree = 1;
        }
        return lay;
    }
    let mut used: [(u64, u64); 4] = [(0, 0); 4];
    let mut n = 0;
    let mut i = 0;
    while i < 4 {
        let o = 446 + i * 16;
        let ty = mbr[o + 4];
        let st = u32::from_le_bytes([mbr[o + 8], mbr[o + 9], mbr[o + 10], mbr[o + 11]]) as u64;
        let ln = u32::from_le_bytes([mbr[o + 12], mbr[o + 13], mbr[o + 14], mbr[o + 15]]) as u64;
        if ty != 0 && ln > 0 && st > 0 && st < d.sectors {
            let e = st.saturating_add(ln).min(d.sectors);
            lay.parts[i] = Some(Part { start: st, len: e - st, ty });
            used[n] = (st, e);
            n += 1;
        }
        i += 1;
    }
    let mut cur = 1u64;
    let mut k = 0;
    while k < n {
        let mut best = k;
        let mut j = k + 1;
        while j < n {
            if used[j].0 < used[best].0 {
                best = j;
            }
            j += 1;
        }
        used.swap(k, best);
        k += 1;
    }
    let mut p = 0;
    let mut idx = 0;
    while p < n && idx < 4 {
        if used[p].0 > cur {
            let e = used[p].0.min(d.sectors);
            if e > cur {
                lay.free[idx] = (cur, e - cur);
                idx += 1;
            }
        }
        if used[p].1 > cur {
            cur = used[p].1;
        }
        p += 1;
    }
    if idx < 4 && d.sectors > cur + 2048 {
        lay.free[idx] = (cur, d.sectors - cur);
        idx += 1;
    }
    lay.nfree = idx;
    lay
}
