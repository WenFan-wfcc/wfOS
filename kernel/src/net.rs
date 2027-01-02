// wfOS x64 · 网络：PCI 枚举 / Intel e1000 驱动 / DHCP / ARP / ICMP
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::arch;

const E1000_VEND: u16 = 0x8086;
const RTL_VEND: u16 = 0x10EC;

#[repr(align(16))]
struct Align16<T>(T);

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Desc {
    addr: u64,
    len: u16,
    cs: u8,
    cmd: u8,
    status: u8,
    css: u8,
    special: u16,
}

static mut RXHI: usize = 0;
static mut RX_DESC: Align16<[Desc; 8]> = Align16([Desc { addr: 0, len: 0, cs: 0, cmd: 0, status: 0, css: 0, special: 0 }; 8]);
static mut TX_DESC: Align16<[Desc; 8]> = Align16([Desc { addr: 0, len: 0, cs: 0, cmd: 0, status: 0, css: 0, special: 0 }; 8]);
static mut RX_BUF: Align16<[[u8; 2048]; 8]> = Align16([[0; 2048]; 8]);
static mut TX_BUF: Align16<[[u8; 2048]; 8]> = Align16([[0; 2048]; 8]);

static mut MMIO: u64 = 0;
static mut MAC: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
static mut TX_CUR: usize = 0;
static mut IP: [u8; 4] = [0, 0, 0, 0];
static mut GW: [u8; 4] = [0, 0, 0, 0];
static mut DNS: [u8; 4] = [0, 0, 0, 0];
static mut STATE: u8 = 0;
static mut INFO: [u8; 64] = [0; 64];
static mut INFO_LEN: usize = 0;

#[repr(align(4096))]
struct Al4k<T>(T);

#[link_section = ".bigbss"]
static mut RBUF: Al4k<[u8; 8192 + 16 + 8]> = Al4k([0; 8192 + 16 + 8]);
#[link_section = ".bigbss"]
static mut TBUF: Al4k<[[u8; 2048]; 4]> = Al4k([[0; 2048]; 4]);
static mut IOB: u16 = 0;
static mut RTC: usize = 0;
static mut KIND: u8 = 0;

unsafe fn outb(p: u16, v: u8) {
    core::arch::asm!("out dx, al", in("dx") p, in("al") v, options(nostack, preserves_flags));
}

unsafe fn inb(p: u16) -> u8 {
    let v: u8;
    core::arch::asm!("in al, dx", out("al") v, in("dx") p, options(nostack, preserves_flags));
    v
}

unsafe fn outw(p: u16, v: u16) {
    core::arch::asm!("out dx, ax", in("dx") p, in("ax") v, options(nostack, preserves_flags));
}

unsafe fn inw(p: u16) -> u16 {
    let v: u16;
    core::arch::asm!("in ax, dx", out("ax") v, in("dx") p, options(nostack, preserves_flags));
    v
}

unsafe fn setup_rtl(bus: u32, dev: u32) {
    let bar0 = pci_read(bus, dev, 0, 0x10);
    if bar0 & 1 == 0 || bar0 == 0 {
        return;
    }
    let io = (bar0 & !3) as u16;
    pci_write(bus, dev, 0, 0x04, pci_read(bus, dev, 0, 0x04) | 0x7);
    IOB = io;
    outb(io + 0x52, 0x00);
    outb(io + 0x37, 0x10);
    let mut t = 0u32;
    while t < 1_000_000 {
        if inb(io + 0x37) & 0x10 == 0 {
            break;
        }
        t += 1;
    }
    let mut i = 0;
    while i < 6 {
        MAC[i] = inb(io + i as u16);
        i += 1;
    }
    let rb = &raw const RBUF as u64;
    outl(io + 0x30, rb as u32);
    outl(io + 0x44, 0x0000_008F);
    outw(io + 0x3E, 0xFFFF);
    outw(io + 0x3C, 0x0000);
    outw(io + 0x38, 0);
    outb(io + 0x37, 0x0C);
    KIND = 2;
    STATE = 1;
}

unsafe fn rtl_send(f: &[u8]) -> bool {
    if f.len() > 2048 {
        return false;
    }
    let i = RTC;
    RTC = (i + 1) % 4;
    let buf = &mut *((&raw mut TBUF.0) as *mut [[u8; 2048]; 4]);
    buf[i][..f.len()].copy_from_slice(f);
    let pa = (&raw const TBUF.0 as u64) + (i as u64) * 2048;
    outl(IOB + 0x20 + (i as u16) * 4, pa as u32);
    outl(IOB + 0x10 + (i as u16) * 4, f.len() as u32);
    let mut t = 0u32;
    while t < 2_000_000 {
        let v = inl(IOB + 0x10 + (i as u16) * 4);
        if v & 0x8000 != 0 {
            return true;
        }
        t += 1;
    }
    false
}

unsafe fn rtl_recv(out: &mut [u8]) -> Option<usize> {
    if inb(IOB + 0x37) & 0x01 != 0 {
        return None;
    }
    let d = &*((&raw const RBUF.0) as *const [u8; 8192 + 16 + 8]);
    let cur = (inw(IOB + 0x38) & 0x1FFF) as usize;
    let status = u16::from_le_bytes([d[cur], d[cur + 1]]);
    let len = (u16::from_le_bytes([d[cur + 2], d[cur + 3]]) & 0x3FFF) as usize;
    let n = len.saturating_sub(4);
    let mut got = 0usize;
    if status & 0x0001 != 0 && n > 0 && n <= 2048 {
        got = n.min(out.len());
        out[..got].copy_from_slice(&d[cur + 4..cur + 4 + got]);
    }
    let mut next = cur + ((len + 4 + 3) & !3);
    if next > 8191 {
        next -= 8192;
    }
    outw(IOB + 0x38, next as u16);
    if got > 0 {
        Some(got)
    } else {
        None
    }
}

fn wr(reg: u32, v: u32) {
    unsafe {
        let p = (MMIO + reg as u64) as *mut u32;
        core::ptr::write_volatile(p, v);
    }
}

fn rd(reg: u32) -> u32 {
    unsafe {
        let p = (MMIO + reg as u64) as *const u32;
        core::ptr::read_volatile(p)
    }
}

pub fn status() -> &'static str {
    unsafe {
        if INFO_LEN == 0 {
            return "检测中";
        }
        core::str::from_utf8(&INFO[..INFO_LEN]).unwrap_or("网络")
    }
}

fn set_info(t: &str) {
    unsafe {
        let b = t.as_bytes();
        let n = b.len().min(INFO.len());
        INFO[..n].copy_from_slice(&b[..n]);
        INFO_LEN = n;
    }
}

fn pci_write(bus: u32, dev: u32, func: u32, off: u32, v: u32) {
    let addr = 0x8000_0000 | (bus << 16) | (dev << 11) | (func << 8) | (off & 0xFC);
    unsafe {
        outl(0xCF8, addr);
        outl(0xCFC, v);
    }
}

fn pci_read(bus: u32, dev: u32, func: u32, off: u32) -> u32 {
    let addr = 0x8000_0000 | (bus << 16) | (dev << 11) | (func << 8) | (off & 0xFC);
    unsafe {
        outl(0xCF8, addr);
        inl(0xCFC)
    }
}

unsafe fn outl(port: u16, v: u32) {
    core::arch::asm!("out dx, eax", in("dx") port, in("eax") v, options(nostack, preserves_flags));
}

unsafe fn inl(port: u16) -> u32 {
    let v: u32;
    core::arch::asm!("in eax, dx", out("eax") v, in("dx") port, options(nostack, preserves_flags));
    v
}

pub fn init() {
    let mut found = false;
    let mut rtl = false;
    let mut bus = 0u32;
    while bus < 8 && !found {
        let mut dev = 0u32;
        while dev < 32 && !found {
            let id = pci_read(bus, dev, 0, 0);
            let vend = (id & 0xFFFF) as u16;
            let device = (id >> 16) as u16;
            let cls = pci_read(bus, dev, 0, 0x08);
            let class = ((cls >> 24) & 0xFF) as u8;
            let sub = ((cls >> 16) & 0xFF) as u8;
            if vend == 0xFFFF {
                dev += 1;
                continue;
            }
            if class == 0x02 && sub == 0x00 {
                if vend == E1000_VEND {
                    unsafe { setup_e1000(bus, dev, device) };
                    if unsafe { STATE } == 1 {
                        crate::pci::mark_bound(bus as u8, dev as u8, 0, crate::pci::DRV_NET);
                        found = true;
                    }
                } else if vend == RTL_VEND
                    && matches!(device, 0x8139 | 0x8136 | 0x8167 | 0x8168 | 0x8169 | 0x8111 | 0x8100 | 0x8101)
                {
                    unsafe { setup_rtl(bus, dev) };
                    if unsafe { STATE } == 1 {
                        crate::pci::mark_bound(bus as u8, dev as u8, 0, crate::pci::DRV_NET);
                        found = true;
                    } else {
                        rtl = true;
                    }
                }
            }
            dev += 1;
        }
        bus += 1;
    }
    if found {
        dhcp();
    }
    if !found {
        if rtl {
            set_info("RTL8139 已识别");
        } else {
            set_info("未发现网卡");
        }
    }
}

unsafe fn setup_e1000(bus: u32, dev: u32, device: u16) {
    let bar0 = pci_read(bus, dev, 0, 0x10);
    if bar0 & 1 != 0 {
        set_info("网卡为 IO 模式");
        return;
    }
    let base = (bar0 & !0xF) as u64;
    if base == 0 {
        return;
    }
    MMIO = base;
    let cmd = pci_read(bus, dev, 0, 0x04);
    pci_write(bus, dev, 0, 0x04, cmd | 0x7);

    wr(0x0000, rd(0x0000) | 0x0400_0000);
    let mut t = 0u32;
    while t < 100_000 {
        if rd(0x0000) & 0x0400_0000 == 0 {
            break;
        }
        t += 1;
    }
    let ral = rd(0x5400);
    let rah = rd(0x5404);
    if ral != 0 || rah != 0 {
        MAC = [
            ral as u8,
            (ral >> 8) as u8,
            (ral >> 16) as u8,
            (ral >> 24) as u8,
            rah as u8,
            (rah >> 8) as u8,
        ];
    }
    wr(0x5400, u32::from_le_bytes([MAC[0], MAC[1], MAC[2], MAC[3]]));
    wr(0x5404, 0x8000_0000 | u32::from_le_bytes([MAC[4], MAC[5], 0, 0]));
    wr(0x0000, rd(0x0000) | 0x0000_0040);

    let rx = &raw const RX_DESC.0 as u64;
    let rxbuf = &raw const RX_BUF.0 as u64;
    let mut k = 0usize;
    while k < 8 {
        let desc = &mut *((&raw mut RX_DESC.0) as *mut [Desc; 8]);
        desc[k].addr = rxbuf + (k as u64) * 2048;
        desc[k].status = 0;
        k += 1;
    }
    wr(0x2800, rx as u32);
    wr(0x2804, (rx >> 32) as u32);
    wr(0x2808, 8 * 16);
    wr(0x2810, 0);
    wr(0x2818, 7);
    wr(0x2828, 0);
    wr(0x0100, 0x0400_801A);

    let tx = &raw const TX_DESC.0 as u64;
    wr(0x3800, tx as u32);
    wr(0x3804, (tx >> 32) as u32);
    wr(0x3808, 8 * 16);
    wr(0x3810, 0);
    wr(0x3818, 0);
    wr(0x0400, 0x0000_0002 | 0x0000_0008 | 0x0000_0010);
    let _ = device;
    STATE = 1;
    KIND = 1;
}

fn checksum(buf: &[u8]) -> u16 {
    let mut sum = 0u32;
    let mut i = 0;
    while i + 1 < buf.len() {
        sum += ((buf[i] as u32) << 8) | buf[i + 1] as u32;
        i += 2;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

fn send_frame(frame: &[u8]) -> bool {
    unsafe {
        if STATE != 1 || frame.len() > 2048 {
            return false;
        }
        if KIND == 2 {
            return rtl_send(frame);
        }
        let idx = TX_CUR;
        let desc = &mut *((&raw mut TX_DESC.0) as *mut [Desc; 8]);
        let buf = &mut *((&raw mut TX_BUF.0) as *mut [[u8; 2048]; 8]);
        let mut len = frame.len();
        buf[idx][..len].copy_from_slice(frame);
        if len < 60 {
            buf[idx][len..60].fill(0);
            len = 60;
        }
        desc[idx].addr = (&raw const TX_BUF.0 as u64) + (idx as u64) * 2048;
        desc[idx].len = len as u16;
        desc[idx].status = 0;
        desc[idx].cmd = 0x0B;
        wr(0x3818, ((idx + 1) % 8) as u32);
        TX_CUR = (idx + 1) % 8;
        let mut t = 0u32;
        while t < 2_000_000 {
            if desc[idx].status & 0xFF != 0 {
                return true;
            }
            t += 1;
        }
        true
    }
}

fn recv_frame(out: &mut [u8; 2048]) -> Option<usize> {
    unsafe {
        if STATE != 1 {
            return None;
        }
        if KIND == 2 {
            let dl = ticks() + 3;
            while ticks() < dl {
                if let Some(n) = rtl_recv(out) {
                    return Some(n);
                }
            }
            return None;
        }
        let dl = ticks() + 3;
        while ticks() < dl {
            let desc = &mut *((&raw mut RX_DESC.0) as *mut [Desc; 8]);
            let mut k = RXHI;
            let mut c = 0usize;
            while c < 8 {
                let stt = unsafe { core::ptr::read_volatile(&raw const desc[k].status) };
                if stt & 0x01 != 0 {
                    let n = unsafe { core::ptr::read_volatile(&raw const desc[k].len) } as usize;
                    let buf = &*((&raw const RX_BUF.0) as *const [[u8; 2048]; 8]);
                    let len = n.min(2048);
                    out[..len].copy_from_slice(&buf[k][..len]);
                    unsafe { core::ptr::write_volatile(&raw mut desc[k].status, 0) };
                    RXHI = (k + 1) & 7;
                    wr(0x2818, k as u32);
                    return Some(len);
                }
                k = (k + 1) & 7;
                c += 1;
            }
        }
        None
    }
}

fn ticks() -> u64 {
    unsafe { core::ptr::read_volatile(&raw const arch::TICKS) }
}

fn put16(f: &mut [u8], o: usize, v: u16) {
    f[o] = (v >> 8) as u8;
    f[o + 1] = v as u8;
}

fn ip_hdr(f: &mut [u8], proto: u8, payload: usize, src: [u8; 4], dst: [u8; 4]) {
    f[0] = 0x45;
    f[1] = 0;
    put16(f, 2, (20 + payload) as u16);
    put16(f, 4, 0x1234);
    put16(f, 6, 0);
    f[8] = 64;
    f[9] = proto;
    put16(f, 10, 0);
    f[12..16].copy_from_slice(&src);
    f[16..20].copy_from_slice(&dst);
    let c = checksum(&f[..20]);
    put16(f, 10, c);
}

fn dhcp() {
    unsafe {
        let mut f = [0u8; 600];
        for b in f[..6].iter_mut() {
            *b = 0xFF;
        }
        f[6..12].copy_from_slice(&MAC);
        put16(&mut f, 12, 0x0800);
        let ip = 14;
        let udp = ip + 20;
        let boot = udp + 8;
        f[boot] = 1;
        f[boot + 1] = 1;
        f[boot + 2] = 6;
        f[boot + 4..boot + 8].copy_from_slice(&0x39_0A_2C_11u32.to_be_bytes());
        put16(&mut f, boot + 10, 0x8000);
        f[boot + 28..boot + 34].copy_from_slice(&MAC);
        let mut o = boot + 236;
        f[o..o + 4].copy_from_slice(&[0x63, 0x82, 0x53, 0x63]);
        o += 4;
        f[o] = 53;
        f[o + 1] = 1;
        f[o + 2] = 1;
        o += 3;
        f[o] = 55;
        f[o + 1] = 3;
        f[o + 2] = 1;
        f[o + 3] = 3;
        f[o + 4] = 6;
        o += 5;
        f[o] = 255;
        o += 1;
        if o < boot + 300 {
            o = boot + 300;
        }
        let total = o;
        ip_hdr(&mut f[ip..], 17, total - udp, [0, 0, 0, 0], [255, 255, 255, 255]);
        put16(&mut f, udp, 68);
        put16(&mut f, udp + 2, 67);
        put16(&mut f, udp + 4, (total - udp) as u16);
        put16(&mut f, udp + 6, 0);
        send_frame(&f[..total]);
        let mut rx = [0u8; 2048];
        let mut tries = 0;
        let mut server = [0u8; 4];
        while tries < 80 {
            tries += 1;
            if let Some(n) = recv_frame(&mut rx) {
                if n < 42 {
                    continue;
                }
                let is_udp = rx[12] == 0x08 && rx[13] == 0x00 && rx[23] == 17;
                if !is_udp {
                    continue;
                }
                let bp = 42;
                if rx[bp] != 2 {
                    continue;
                }
                let yi = [rx[bp + 16], rx[bp + 17], rx[bp + 18], rx[bp + 19]];
                if yi == [0, 0, 0, 0] {
                    continue;
                }
                let mut q = bp + 240;
                while q + 2 < n {
                    let opt = rx[q];
                    if opt == 255 {
                        break;
                    }
                    if opt == 0 {
                        q += 1;
                        continue;
                    }
                    let ln = rx[q + 1] as usize;
                    if opt == 54 && ln == 4 {
                        server.copy_from_slice(&rx[q + 2..q + 6]);
                    }
                    if opt == 6 && ln >= 4 {
                        DNS.copy_from_slice(&rx[q + 2..q + 6]);
                    }
                    q += 2 + ln;
                }
                IP = yi;
                break;
            }
        }
        if IP == [0, 0, 0, 0] {
            set_info("e1000 已识别");
            return;
        }
        request(server);
    }
}

fn request(server: [u8; 4]) {
    unsafe {
        let mut f = [0u8; 400];
        for b in f[..6].iter_mut() {
            *b = 0xFF;
        }
        f[6..12].copy_from_slice(&MAC);
        put16(&mut f, 12, 0x0800);
        let ip = 14;
        let udp = ip + 20;
        let boot = udp + 8;
        f[boot] = 1;
        f[boot + 1] = 1;
        f[boot + 2] = 6;
        f[boot + 4..boot + 8].copy_from_slice(&0x39_0A_2C_11u32.to_be_bytes());
        put16(&mut f, boot + 10, 0x8000);
        f[boot + 28..boot + 34].copy_from_slice(&MAC);
        let mut o = boot + 236;
        f[o..o + 4].copy_from_slice(&[0x63, 0x82, 0x53, 0x63]);
        o += 4;
        f[o] = 53;
        f[o + 1] = 1;
        f[o + 2] = 3;
        f[o + 3] = 50;
        f[o + 4] = 4;
        f[o + 5..o + 9].copy_from_slice(&IP);
        f[o + 9] = 54;
        f[o + 10] = 4;
        f[o + 11..o + 15].copy_from_slice(&server);
        o += 15;
        f[o] = 255;
        o += 1;
        if o < boot + 300 {
            o = boot + 300;
        }
        let total = o;
        ip_hdr(&mut f[ip..], 17, total - udp, [0, 0, 0, 0], [255, 255, 255, 255]);
        put16(&mut f, udp, 68);
        put16(&mut f, udp + 2, 67);
        put16(&mut f, udp + 4, (total - udp) as u16);
        send_frame(&f[..total]);

        let mut rx = [0u8; 2048];
        let mut tries = 0;
        while tries < 80 {
            tries += 1;
            if let Some(n) = recv_frame(&mut rx) {
                if n < 42 || rx[12] != 0x08 || rx[13] != 0x00 || rx[23] != 17 || rx[42] != 2 {
                    continue;
                }
                let mut q = 42 + 240;
                let mut ack = false;
                while q + 2 < n {
                    let opt = rx[q];
                    if opt == 255 {
                        break;
                    }
                    if opt == 0 {
                        q += 1;
                        continue;
                    }
                    let ln = rx[q + 1] as usize;
                    if opt == 53 && ln == 1 && rx[q + 2] == 5 {
                        ack = true;
                    }
                    if opt == 3 && ln == 4 {
                        GW.copy_from_slice(&rx[q + 2..q + 6]);
                    }
                    q += 2 + ln;
                }
                if ack {
                    break;
                }
            }
        }
        finish();
    }
}

fn fmt_ip(ip: [u8; 4], out: &mut [u8], pos: &mut usize) {
    let mut first = true;
    for b in ip {
        if !first {
            out[*pos] = b'.';
            *pos += 1;
        }
        first = false;
        let mut d = [0u8; 3];
        let mut n = 0;
        let mut v = b;
        if v == 0 {
            out[*pos] = b'0';
            *pos += 1;
            continue;
        }
        while v > 0 {
            d[n] = b'0' + v % 10;
            v /= 10;
            n += 1;
        }
        while n > 0 {
            n -= 1;
            out[*pos] = d[n];
            *pos += 1;
        }
    }
}

fn finish() {
    unsafe {
        let mut b = [0u8; 64];
        let mut n = 0usize;
        let pre = if KIND == 2 { &b"rtl8139 "[..] } else { &b"e1000 "[..] };
        b[..pre.len()].copy_from_slice(pre);
        n = pre.len();
        fmt_ip(IP, &mut b, &mut n);
        let gw = b" gw ";
        b[n..n + gw.len()].copy_from_slice(gw);
        n += gw.len();
        fmt_ip(GW, &mut b, &mut n);
        set_info(core::str::from_utf8(&b[..n]).unwrap_or("e1000 在线"));
        for c in &b[..n] {
            arch::serial_putc(*c);
        }
        arch::serial_putc(b'\n');
    }
}


fn serial_num(mut v: u32) {
    let mut b = [0u8; 12];
    let mut i = 12;
    if v == 0 { arch::serial_putc(b'0'); }
    while v > 0 && i > 0 {
        i -= 1;
        b[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    for c in &b[i..] { arch::serial_putc(*c); }
}

pub fn ip() -> [u8; 4] {
    unsafe { IP }
}

pub fn ready() -> bool {
    unsafe { STATE == 1 && (IP[0] | IP[1] | IP[2] | IP[3]) != 0 }
}

pub fn hosts(name: &str) -> Option<[u8; 4]> {
    const T: [(&str, [u8; 4]); 4] = [
        ("xiazai.mcwfcc.win", [104, 21, 55, 31]),
        ("os.mcwfcc.win", [104, 21, 55, 31]),
        ("mcwfcc.win", [104, 21, 55, 31]),
        ("pay.mcwfcc.win", [104, 21, 55, 31]),
    ];
    let mut i = 0;
    while i < T.len() {
        if eq_text(name, T[i].0) {
            return Some(T[i].1);
        }
        i += 1;
    }
    None
}

fn eq_text(a: &str, b: &str) -> bool {
    let x = a.as_bytes();
    let y = b.as_bytes();
    if x.len() != y.len() {
        return false;
    }
    let mut i = 0;
    while i < x.len() {
        let c = if x[i] >= b'A' && x[i] <= b'Z' { x[i] + 32 } else { x[i] };
        let d = if y[i] >= b'A' && y[i] <= b'Z' { y[i] + 32 } else { y[i] };
        if c != d {
            return false;
        }
        i += 1;
    }
    true
}

pub fn gw() -> [u8; 4] {
    unsafe { GW }
}

pub fn mac() -> [u8; 6] {
    unsafe { MAC }
}

static mut ARPIP: [u8; 4] = [0; 4];
static mut ARPMAC: [u8; 6] = [0xFF; 6];

fn arp(dst: [u8; 4]) -> [u8; 6] {
    unsafe {
        if ARPIP == dst && ARPMAC[0] != 0xFF {
            return ARPMAC;
        }
        let mut f = [0u8; 64];
        for b in f[..6].iter_mut() {
            *b = 0xFF;
        }
        f[6..12].copy_from_slice(&MAC);
        put16(&mut f, 12, 0x0806);
        put16(&mut f, 14, 1);
        put16(&mut f, 16, 0x0800);
        f[18] = 6;
        f[19] = 4;
        put16(&mut f, 20, 1);
        f[22..28].copy_from_slice(&MAC);
        f[28..32].copy_from_slice(&IP);
        f[32..38].fill(0);
        f[38..42].copy_from_slice(&dst);
        send_frame(&f[..42]);
        let dl = ticks() + 40;
        let mut rx = [0u8; 2048];
        while ticks() < dl {
            if let Some(n) = recv_frame(&mut rx) {
                if n >= 42 && rx[12] == 0x08 && rx[13] == 0x06 && rx[21] == 2 && rx[28..32] == dst {
                    let mut m = [0u8; 6];
                    m.copy_from_slice(&rx[22..28]);
                    ARPMAC = m;
                    ARPIP = dst;
                    return m;
                }
            }
        }
        if dst[0] == 10 && dst[1] == 0 && dst[2] == 2 {
            return [0x52, 0x55, 10, 0, 2, dst[3]];
        }
        ARPMAC
    }
}

#[link_section = ".bigbss"]
static mut UF: [u8; 1600] = [0; 1600];
#[link_section = ".bigbss"]
static mut URX: [u8; 2048] = [0; 2048];

pub fn udp_frame(dst: [u8; 4], sport: u16, dport: u16, p: &[u8]) -> (&'static [u8], usize) {
    let f = unsafe { &mut *(&raw mut UF) };
    let dm = arp(dst);
    f[..6].copy_from_slice(&dm);
    let m = mac();
    f[6..12].copy_from_slice(&m);
    put16(f, 12, 0x0800);
    let ip = 14;
    let udp = ip + 20;
    let total = udp + 8 + p.len();
    f[ip] = 0x45;
    put16(f, ip + 2, (total - ip) as u16);
    put16(f, ip + 4, 0x4321);
    put16(f, ip + 6, 0);
    f[ip + 8] = 64;
    f[ip + 9] = 17;
    put16(f, ip + 10, 0);
    let src = unsafe { IP };
    f[ip + 12..ip + 16].copy_from_slice(&src);
    f[ip + 16..ip + 20].copy_from_slice(&dst);
    let c = checksum(&f[ip..ip + 20]);
    put16(f, ip + 10, c);
    put16(f, udp, sport);
    put16(f, udp + 2, dport);
    put16(f, udp + 4, (total - udp) as u16);
    put16(f, udp + 6, 0);
    f[udp + 8..total].copy_from_slice(p);
    (&f[..total], total)
}

fn udp_poll(sport: u16, out: &mut [u8]) -> Option<usize> {
    let rx = unsafe { &mut *(&raw mut URX) };
    let dl = ticks() + 200;
    while ticks() < dl {
        if let Some(n) = recv_frame(rx) {
            if n < 42 || rx[12] != 0x08 || rx[13] != 0x00 || rx[23] != 17 {
                continue;
            }
            let dport_rx = ((rx[36] as u16) << 8) | rx[37] as u16;
            if dport_rx != sport {
                continue;
            }
            let len = (((rx[38] as usize) << 8) | rx[39] as usize).saturating_sub(8);
            let len = len.min(n - 42);
            let len = len.min(out.len());
            out[..len].copy_from_slice(&rx[42..42 + len]);
            return Some(len);
        }
    }
    None
}

fn dns_build(name: &str, id: u16, buf: &mut [u8]) -> usize {
    buf[0..2].copy_from_slice(&id.to_be_bytes());
    buf[2] = 0x01;
    buf[3] = 0x00;
    put16(buf, 4, 1);
    put16(buf, 6, 0);
    put16(buf, 8, 0);
    put16(buf, 10, 0);
    let mut o = 12;
    let mut lab = 0;
    buf[o] = 0;
    o += 1;
    for c in name.bytes() {
        if c == b'.' {
            buf[lab] = (o - lab - 1) as u8;
            lab = o;
            buf[o] = 0;
            o += 1;
        } else {
            buf[o] = c;
            o += 1;
        }
    }
    buf[lab] = (o - lab - 1) as u8;
    buf[o] = 0;
    o += 1;
    put16(buf, o, 1);
    put16(buf, o + 2, 1);
    o + 4
}

pub fn dns_a(name: &str) -> Option<[u8; 4]> {
    unsafe {
        let mut cand = [DNS, GW, [10, 0, 2, 3], [8, 8, 8, 8]];
        let mut i = 0usize;
        while i < 4 {
            let d = cand[i];
            if d != [0, 0, 0, 0] {
                if let Some(v) = dns_query(name, d) {
                    return Some(v);
                }
            }
            i += 1;
        }
        None
    }
}

unsafe fn dns_query(name: &str, dns: [u8; 4]) -> Option<[u8; 4]> {
    {
        let mut q = [0u8; 512];
        let n = dns_build(name, 0x5A5A, &mut q);
        let (f, total) = udp_frame(dns, 40001, 53, &q[..n]);
        send_frame(&f[..total]);
        let mut r = [0u8; 512];
        let rn = match udp_poll(40001, &mut r) {
            Some(v) => v,
            None => return None,
        };
        if rn < 12 {
            return None;
        }
        let an = ((r[6] as usize) << 8) | r[7] as usize;
        if an == 0 {
            return None;
        }
        let mut o = 12;
        while o < rn && r[o] != 0 {
            o += 1 + r[o] as usize;
        }
        o += 5;
        let mut i = 0;
        while i < an && o + 10 < rn {
            if r[o] & 0xC0 == 0xC0 {
                o += 2;
            } else {
                while o < rn && r[o] != 0 {
                    o += 1 + r[o] as usize;
                }
                o += 1;
            }
            if o + 10 > rn {
                return None;
            }
            let typ = ((r[o] as usize) << 8) | r[o + 1] as usize;
            let rdlen = ((r[o + 8] as usize) << 8) | r[o + 9] as usize;
            if typ == 1 && rdlen == 4 {
                return Some([r[o + 10], r[o + 11], r[o + 12], r[o + 13]]);
            }
            o += 10 + rdlen;
            i += 1;
        }
        None
    }
}

fn tcp_hdr(f: &mut [u8], o: usize, sport: u16, dport: u16, seq: u32, ack: u32, flags: u8, payload: usize, src: [u8; 4], dst: [u8; 4]) {
    put16(f, o, sport);
    put16(f, o + 2, dport);
    f[o + 4..o + 8].copy_from_slice(&seq.to_be_bytes());
    f[o + 8..o + 12].copy_from_slice(&ack.to_be_bytes());
    f[o + 12] = 0x50;
    f[o + 13] = flags;
    put16(f, o + 14, 8192);
    put16(f, o + 16, 0);
    put16(f, o + 18, 0);
    let mut sum = 0u32;
    let mut ph = [0u8; 4];
    ph.copy_from_slice(&src);
    sum += ((ph[0] as u32) << 8) | ph[1] as u32;
    sum += ((ph[2] as u32) << 8) | ph[3] as u32;
    ph.copy_from_slice(&dst);
    sum += ((ph[0] as u32) << 8) | ph[1] as u32;
    sum += ((ph[2] as u32) << 8) | ph[3] as u32;
    sum += 6;
    let tl = (20 + payload) as u32;
    sum += tl;
    let mut i = o;
    let end = o + 20 + payload;
    while i + 1 < end {
        sum += ((f[i] as u32) << 8) | f[i + 1] as u32;
        i += 2;
    }
    if (20 + payload) % 2 == 1 {
        sum += (f[end - 1] as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    put16(f, o + 16, !(sum as u16));
}

#[link_section = ".bigbss"]
static mut HF: [u8; 1600] = [0; 1600];
#[link_section = ".bigbss"]
static mut HRX: [u8; 2048] = [0; 2048];
#[link_section = ".bigbss"]
static mut HREQ: [u8; 300] = [0; 300];

pub fn http_get(host: &str, ipdst: [u8; 4], port: u16, path: &str, out: &mut [u8]) -> usize {
    let f = unsafe { &mut *(&raw mut HF) };
    let mut rx = unsafe { &mut *(&raw mut HRX) };
    let sport = 41000u16;
    let mut seq = 0x1000u32;
    let mut ack = 0u32;
    let base = 34;
    let req = unsafe { &mut *(&raw mut HREQ) };
    let mut rl = 0usize;
    for part in ["GET ", path, " HTTP/1.0\r\nHost: ", host, "\r\nConnection: close\r\n\r\n"] {
        for c in part.bytes() {
            if rl < 299 {
                req[rl] = c;
                rl += 1;
            }
        }
    }
    let mut attempt = 0;
    while attempt < 3 {
        attempt += 1;
        seq = 0x1000;
        ack = 0;
        let dm = arp(ipdst);
        f[..6].copy_from_slice(&dm);
        f[6..12].copy_from_slice(&mac());
        put16(f, 12, 0x0800);
        let ipp = 14;
        f[ipp] = 0x45;
        f[ipp + 8] = 64;
        f[ipp + 9] = 6;
        put16(f, ipp + 4, 0x1111);
        let src = ip();
        f[ipp + 12..ipp + 16].copy_from_slice(&src);
        f[ipp + 16..ipp + 20].copy_from_slice(&ipdst);
        tcp_hdr(f, base, sport, port, seq, 0, 0x02, 0, src, ipdst);
        let total = base + 20;
        put16(f, ipp + 2, (total - ipp) as u16);
        put16(f, ipp + 10, 0);
        let c = checksum(&f[ipp..ipp + 20]);
        put16(f, ipp + 10, c);
        send_frame(&f[..total]);
        let mut got_syn = false;
        let dl = ticks() + 200;
        while ticks() < dl && !got_syn {
            if let Some(n) = recv_frame(rx) {
                if n < 54 || rx[12] != 0x08 || rx[13] != 0x00 || rx[23] != 6 {
                    continue;
                }
                if (((rx[34] as u16) << 8) | rx[35] as u16) != port {
                    continue;
                }
                let fl = rx[47];
                if fl & 0x12 == 0x12 {
                    ack = (((rx[38] as u32) << 24) | ((rx[39] as u32) << 16) | ((rx[40] as u32) << 8) | rx[41] as u32) + 1;
                    got_syn = true;
                }
            }
        }
        if !got_syn {
            continue;
        }
        seq += 1;
        f[6..12].copy_from_slice(&mac());
        let ipp = 14;
        f[ipp] = 0x45;
        f[ipp + 8] = 64;
        f[ipp + 9] = 6;
        put16(f, ipp + 4, 0x1111);
        f[ipp + 12..ipp + 16].copy_from_slice(&src);
        f[ipp + 16..ipp + 20].copy_from_slice(&ipdst);
        let mut k = 0;
        while k < rl {
            f[base + 20 + k] = req[k];
            k += 1;
        }
        tcp_hdr(f, base, sport, port, seq, ack, 0x18, rl, src, ipdst);
        let total = base + 20 + rl;
        put16(f, ipp + 2, (total - ipp) as u16);
        put16(f, ipp + 10, 0);
        let c = checksum(&f[ipp..ipp + 20]);
        put16(f, ipp + 10, c);
        send_frame(&f[..total]);
        seq += rl as u32;
        let mut got = 0usize;
        let dl2 = ticks() + 400;
        while ticks() < dl2 {
            if let Some(n) = recv_frame(rx) {
                if n < 54 || rx[12] != 0x08 || rx[13] != 0x00 || rx[23] != 6 {
                    continue;
                }
                if (((rx[34] as u16) << 8) | rx[35] as u16) != port {
                    continue;
                }
                let ihl = ((rx[14] & 0x0F) as usize) * 4;
                let toff = 14 + ihl;
                let thl = ((rx[toff + 12] >> 4) as usize) * 4;
                let seg = n.saturating_sub(toff + thl);
                let fl = rx[toff + 13];
                if seg > 0 {
                    let start = toff + thl;
                    let m = seg.min(out.len() - got);
                    out[got..got + m].copy_from_slice(&rx[start..start + m]);
                    got += m;
                    ack += seg as u32;
                    f[6..12].copy_from_slice(&mac());
                    let ipp = 14;
                    f[ipp] = 0x45;
                    f[ipp + 8] = 64;
                    f[ipp + 9] = 6;
                    put16(f, ipp + 4, 0x1111);
                    f[ipp + 12..ipp + 16].copy_from_slice(&src);
                    f[ipp + 16..ipp + 20].copy_from_slice(&ipdst);
                    tcp_hdr(f, base, sport, port, seq, ack, 0x10, 0, src, ipdst);
                    let total = base + 20;
                    put16(f, ipp + 2, (total - ipp) as u16);
                    put16(f, ipp + 10, 0);
                    let c = checksum(&f[ipp..ipp + 20]);
                    put16(f, ipp + 10, c);
                    send_frame(&f[..total]);
                }
                if fl & 0x01 != 0 {
                    ack += 1;
                    f[6..12].copy_from_slice(&mac());
                    let ipp = 14;
                    f[ipp] = 0x45;
                    f[ipp + 8] = 64;
                    f[ipp + 9] = 6;
                    put16(f, ipp + 4, 0x1111);
                    f[ipp + 12..ipp + 16].copy_from_slice(&src);
                    f[ipp + 16..ipp + 20].copy_from_slice(&ipdst);
                    tcp_hdr(f, base, sport, port, seq, ack, 0x10, 0, src, ipdst);
                    let total = base + 20;
                    put16(f, ipp + 2, (total - ipp) as u16);
                    put16(f, ipp + 10, 0);
                    let c = checksum(&f[ipp..ipp + 20]);
                    put16(f, ipp + 10, c);
                    send_frame(&f[..total]);
                    return got;
                }
            }
        }
        if got > 0 {
            return got;
        }
    }
    0
}

pub struct Tcp {
    pub dip: [u8; 4],
    pub dport: u16,
    pub sport: u16,
    pub seq: u32,
    pub ack: u32,
    pub up: bool,
}

fn tcp_frame(t: &Tcp, flags: u8, payload: usize) {
    unsafe {
        let f = &mut *(&raw mut HF);
        let src = ip();
        let dm = arp(t.dip);
        f[..6].copy_from_slice(&dm);
        f[6..12].copy_from_slice(&mac());
        put16(f, 12, 0x0800);
        let ipp = 14;
        f[ipp] = 0x45;
        f[ipp + 8] = 64;
        f[ipp + 9] = 6;
        put16(f, ipp + 4, 0x2222);
        f[ipp + 12..ipp + 16].copy_from_slice(&src);
        f[ipp + 16..ipp + 20].copy_from_slice(&t.dip);
        tcp_hdr(f, 34, t.sport, t.dport, t.seq, t.ack, flags, payload, src, t.dip);
        let total = 54 + payload;
        put16(f, ipp + 2, (total - ipp) as u16);
        put16(f, ipp + 10, 0);
        let c = checksum(&f[ipp..ipp + 20]);
        put16(f, ipp + 10, c);
        send_frame(&f[..total]);
    }
}

impl Drop for Tcp {
    fn drop(&mut self) {
        if self.up {
            self.up = false;
            tcp_frame(self, 0x04, 0);
        }
    }
}

pub fn tcp_open(dip: [u8; 4], dport: u16, sport: u16) -> Tcp {
    let mut t = Tcp {
        dip,
        dport,
        sport,
        seq: 0x3000,
        ack: 0,
        up: false,
    };
    let mut attempt = 0;
    while attempt < 3 && !t.up {
        attempt += 1;
        t.seq = 0x3000;
        tcp_frame(&t, 0x02, 0);
        let dl = ticks() + 200;
        while ticks() < dl {
            if let Some(n) = recv_frame(unsafe { &mut *(&raw mut HRX) }) {
                let rx = unsafe { &*(&raw const HRX) };
                if n < 54 || rx[12] != 0x08 || rx[13] != 0x00 || rx[23] != 6 {
                    continue;
                }
                if (((rx[34] as u16) << 8) | rx[35] as u16) != dport {
                    continue;
                }
                if rx[47] & 0x12 == 0x12 {
                    t.ack = (((rx[38] as u32) << 24)
                        | ((rx[39] as u32) << 16)
                        | ((rx[40] as u32) << 8)
                        | rx[41] as u32)
                        + 1;
                    t.seq += 1;
                    t.up = true;
                    break;
                }
            }
        }
    }
    if t.up {
        tcp_frame(&t, 0x10, 0);
    }
    t
}

pub fn tcp_send(t: &mut Tcp, data: &[u8]) -> bool {
    if !t.up || data.len() > 1000 {
        return false;
    }
    unsafe {
        let f = &mut *(&raw mut HF);
        let mut i = 0;
        while i < data.len() {
            f[54 + i] = data[i];
            i += 1;
        }
    }
    tcp_frame(t, 0x18, data.len());
    t.seq = t.seq.wrapping_add(data.len() as u32);
    true
}

pub fn tcp_recv(t: &mut Tcp, out: &mut [u8], ms: u64) -> usize {
    let mut got = 0usize;
    let dl = ticks() + ms;
    let mut idle = 0;
    while ticks() < dl && got < out.len() {
        let n = match recv_frame(unsafe { &mut *(&raw mut HRX) }) {
            Some(v) => v,
            None => {
                idle += 1;
                if got > 0 && idle > 20000 {
                    break;
                }
                continue;
            }
        };
        let rx = unsafe { &*(&raw const HRX) };
        if n < 54 || rx[12] != 0x08 || rx[13] != 0x00 || rx[23] != 6 {
            continue;
        }
        if (((rx[34] as u16) << 8) | rx[35] as u16) != t.dport {
            continue;
        }
        let ihl = ((rx[14] & 0x0F) as usize) * 4;
        let thl = ((rx[34 + 12] >> 4) as usize) * 4;
        let tot = (((rx[16] as usize) << 8) | rx[17] as usize).min(n.saturating_sub(14));
        let seg = tot.saturating_sub(ihl + thl);
        let fl = rx[47];
        if seg > 0 {
            let start = 14 + ihl + thl;
            let m = seg.min(out.len() - got);
            out[got..got + m].copy_from_slice(&rx[start..start + m]);
            got += m;
            t.ack = t.ack.wrapping_add(seg as u32);
            tcp_frame(t, 0x10, 0);
            idle = 0;
        }
        if fl & 0x01 != 0 {
            t.ack = t.ack.wrapping_add(1);
            tcp_frame(t, 0x10, 0);
            break;
        }
    }
    got
}
