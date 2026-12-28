// wfOS x64 · 网络：PCI 枚举 / Intel e1000 驱动 / DHCP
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

static mut RX_DESC: Align16<[Desc; 8]> = Align16([Desc { addr: 0, len: 0, cs: 0, cmd: 0, status: 0, css: 0, special: 0 }; 8]);
static mut TX_DESC: Align16<[Desc; 8]> = Align16([Desc { addr: 0, len: 0, cs: 0, cmd: 0, status: 0, css: 0, special: 0 }; 8]);
static mut RX_BUF: Align16<[[u8; 2048]; 8]> = Align16([[0; 2048]; 8]);
static mut TX_BUF: Align16<[[u8; 2048]; 8]> = Align16([[0; 2048]; 8]);

static mut MMIO: u64 = 0;
static mut MAC: [u8; 6] = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
static mut TX_CUR: usize = 0;
static mut IP: [u8; 4] = [0, 0, 0, 0];
static mut GW: [u8; 4] = [0, 0, 0, 0];
static mut STATE: u8 = 0;
static mut INFO: [u8; 64] = [0; 64];
static mut INFO_LEN: usize = 0;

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
                        found = true;
                    }
                } else if vend == RTL_VEND && device == 0x8139 {
                    rtl = true;
                }
            }
            dev += 1;
        }
        bus += 1;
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
    dhcp();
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
        let idx = TX_CUR;
        let desc = &mut *((&raw mut TX_DESC.0) as *mut [Desc; 8]);
        let buf = &mut *((&raw mut TX_BUF.0) as *mut [[u8; 2048]; 8]);
        buf[idx][..frame.len()].copy_from_slice(frame);
        desc[idx].addr = (&raw const TX_BUF.0 as u64) + (idx as u64) * 2048;
        desc[idx].len = frame.len() as u16;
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
        let mut t = 0u32;
        while t < 20_000_000 {
            let desc = &mut *((&raw mut RX_DESC.0) as *mut [Desc; 8]);
            let mut k = 0usize;
            while k < 8 {
                if desc[k].status & 0x01 != 0 {
                    let n = desc[k].len as usize;
                    let buf = &*((&raw const RX_BUF.0) as *const [[u8; 2048]; 8]);
                    let len = n.min(2048);
                    out[..len].copy_from_slice(&buf[k][..len]);
                    desc[k].status = 0;
                    wr(0x2818, k as u32);
                    return Some(len);
                }
                k += 1;
            }
            t += 1;
        }
        None
    }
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
        while tries < 6 {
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
        while tries < 6 {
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
        let pre = b"e1000 ";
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
