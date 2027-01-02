// wfOS x64 · EHCI 主机控制器 + USB HID boot 键盘/鼠标（QEMU usb-ehci）
// 仅 root port 高速设备、异步调度链表（QH/qTD）、控制传输 + 中断 IN 轮询；复用 UHCI HID 报告解析。
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{fence, Ordering};

const USBCMD: u32 = 0x00;
const USBSTS: u32 = 0x04;
const USBINTR: u32 = 0x08;
const FRINDEX: u32 = 0x0C;
const CTRLDSSEGMENT: u32 = 0x10;
const PERIODICLISTBASE: u32 = 0x14;
const ASYNCLISTADDR: u32 = 0x18;
const CONFIGFLAG: u32 = 0x40;
const PORTSC: u32 = 0x44;

const CMD_RS: u32 = 1 << 0;
const CMD_HCRESET: u32 = 1 << 1;
const CMD_ASE: u32 = 1 << 5;
const CMD_ITC: u32 = 8 << 16;
const STS_HALT: u32 = 1 << 12;
const STS_ASS: u32 = 1 << 15;
const STS_REC: u32 = 1 << 13;

const PORT_CCS: u32 = 1 << 0;
const PORT_CSC: u32 = 1 << 1;
const PORT_PED: u32 = 1 << 2;
const PORT_PEC: u32 = 1 << 3;
const PORT_OCC: u32 = 1 << 5;
const PORT_PR: u32 = 1 << 8;
const PORT_PP: u32 = 1 << 12;
const PORT_RWC: u32 = PORT_CSC | PORT_PEC | PORT_OCC;

const TOK_OUT: u32 = 0 << 8;
const TOK_IN: u32 = 1 << 8;
const TOK_SETUP: u32 = 2 << 8;
const TOK_IOC: u32 = 1 << 15;
const TOK_DTOGGLE: u32 = 1 << 31;
const TOK_ACTIVE: u32 = 1 << 7;
const TOK_HALT: u32 = 1 << 6;
const TOK_ERR: u32 = 0x78;

#[repr(C, align(32))]
#[derive(Clone, Copy)]
struct Qh([u32; 12]);
const ZQH: Qh = Qh([0; 12]);
#[repr(C, align(32))]
#[derive(Clone, Copy)]
struct Qtd([u32; 8]);
const ZQTD: Qtd = Qtd([0; 8]);

#[repr(align(4096))]
struct Buf8([u8; 8]);
#[repr(align(4096))]
struct Buf16([u8; 16]);
#[repr(align(4096))]
struct Buf256([u8; 256]);

static mut ASYNC_HEAD: Qh = ZQH;
static mut CTRL_QH: Qh = ZQH;
static mut KBD_QH: Qh = ZQH;
static mut MOUSE_QH: Qh = ZQH;
static mut CTRL_QTD: [Qtd; 3] = [ZQTD; 3];
static mut KBD_QTD: Qtd = ZQTD;
static mut MOUSE_QTD: Qtd = ZQTD;
static mut SETUP: Buf8 = Buf8([0; 8]);
static mut XBUF: Buf256 = Buf256([0; 256]);
static mut KBD_BUF: Buf16 = Buf16([0; 16]);
static mut MOUSE_BUF: Buf16 = Buf16([0; 16]);

static mut BASE: u32 = 0;
static mut OP: u32 = 0;
static mut READY: bool = false;
static mut KBD_ON: bool = false;
static mut MOUSE_ON: bool = false;
static mut KBD_DEV: u8 = 0;
static mut KBD_MAXP: u8 = 0;
static mut KBD_TOGGLE: u32 = 0;
static mut KBD_ERR: u32 = 0;
static mut MOUSE_DEV: u8 = 0;
static mut MOUSE_MAXP: u8 = 0;
static mut MOUSE_TOGGLE: u32 = 0;
static mut MOUSE_ERR: u32 = 0;
static mut NEXT_ADDR: u8 = 1;

fn rd32(a: u32) -> u32 { unsafe { read_volatile(a as *const u32) } }
fn wr32(a: u32, v: u32) { unsafe { write_volatile(a as *mut u32, v) } }
fn pr(bus: u32, dev: u32, off: u32) -> u32 {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (off & 0xFC);
    unsafe {
        core::arch::asm!("out dx, eax", in("dx") 0xCF8u16, in("eax") a, options(nostack));
        let v: u32;
        core::arch::asm!("in eax, dx", in("dx") 0xCFCu16, out("eax") v, options(nostack));
        v
    }
}
fn pw(bus: u32, dev: u32, off: u32, v: u32) {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (off & 0xFC);
    unsafe {
        core::arch::asm!("out dx, eax", in("dx") 0xCF8u16, in("eax") a, options(nostack));
        core::arch::asm!("out dx, eax", in("dx") 0xCFCu16, in("eax") v, options(nostack));
    }
}
fn delay_ms(ms: u64) { crate::arch::wait_ticks((ms + 9) / 10); }
fn ticks() -> u64 { unsafe { read_volatile(&raw const crate::arch::TICKS) } }
fn log(s: &str) {
    crate::console::puts("[ehci] ");
    crate::console::puts(s);
    crate::console::puts("\n");
}
fn loghex(m: &str, v: u32) {
    crate::console::puts("[ehci] ");
    crate::console::puts(m);
    crate::console::puts("=0x");
    unsafe { crate::put_hex(v as u64) };
    crate::console::puts("\n");
}

fn find() -> Option<(u32, u32, u32)> {
    let mut bus = 0u32;
    while bus < 16 {
        let mut dev = 0u32;
        while dev < 32 {
            let id = pr(bus, dev, 0);
            if id & 0xFFFF != 0xFFFF {
                let cls = pr(bus, dev, 0x08);
                if (cls >> 24) & 0xFF == 0x0C && (cls >> 16) & 0xFF == 0x03 && (cls >> 8) & 0xFF == 0x20 {
                    let b0 = pr(bus, dev, 0x10);
                    if b0 & 1 == 0 && b0 != 0 {
                        if (b0 & 6) == 4 {
                            let hi = pr(bus, dev, 0x14);
                            if hi != 0 {
                                log("BAR above 4GiB, skipped");
                                return None;
                            }
                        }
                        return Some((b0 & !0xF, bus, dev));
                    }
                }
            }
            dev += 1;
        }
        bus += 1;
    }
    None
}

unsafe fn qh_addr(q: *const Qh) -> u32 { q as u32 }
unsafe fn qtd_addr(q: *const Qtd) -> u32 { q as u32 }

unsafe fn qh_link(to: u32) -> u32 { to | 2 } // QH type = 1 (bits 2:1)
unsafe fn qtd_term() -> u32 { 1 }            // terminator bit0

unsafe fn fill_qtd(q: *mut Qtd, next: u32, alt: u32, token: u32, buf: u32) {
    let p = q as *mut u32;
    write_volatile(p.add(0), next);
    write_volatile(p.add(1), alt);
    write_volatile(p.add(2), token);
    write_volatile(p.add(3), buf & 0xFFFF_F000);
    write_volatile(p.add(4), 0);
    write_volatile(p.add(5), 0);
    write_volatile(p.add(6), 0);
    write_volatile(p.add(7), 0);
}

unsafe fn qh_epchar(dev: u8, ep: u8, maxp: u8, control: bool) -> u32 {
    (8u32 << 28) // NAK reload
        | (if control { 1 << 27 } else { 0 })
        | ((maxp as u32) << 16)
        | (1 << 14) // DTC: data toggle from qTD
        | (2u32 << 12) // high speed
        | ((ep as u32) << 8)
        | (dev as u32 & 0x7F)
}

unsafe fn setup_qh(qh: *mut Qh, dev: u8, ep: u8, maxp: u8, control: bool, next_qtd: u32) {
    let p = qh as *mut u32;
    let link = read_volatile(p.add(0)); // keep circular horizontal link
    write_volatile(p.add(1), qh_epchar(dev, ep, maxp, control));
    write_volatile(p.add(2), 0);
    write_volatile(p.add(3), 0);
    write_volatile(p.add(4), next_qtd);
    write_volatile(p.add(5), 1);
    write_volatile(p.add(6), 0);
    let mut i = 7usize;
    while i < 12 {
        write_volatile(p.add(i), 0);
        i += 1;
    }
    write_volatile(p.add(0), link);
}

unsafe fn ctrl(maxp: u8, dev: u8, bm: u8, req: u8, val: u16, idx: u16, data: *mut u8, len: usize, dir_in: bool) -> Option<usize> {
    let sb = &mut *(&raw mut SETUP.0 as *mut [u8; 8]);
    sb[0] = bm;
    sb[1] = req;
    sb[2] = val as u8;
    sb[3] = (val >> 8) as u8;
    sb[4] = idx as u8;
    sb[5] = (idx >> 8) as u8;
    sb[6] = len as u8;
    sb[7] = (len >> 8) as u8;
    let setup_buf = addr_of!(SETUP.0) as u32;
    let q0 = addr_of_mut!(CTRL_QTD[0]);
    let has_data = len > 0;
    let di = if has_data { 1usize } else { 1usize };
    let si = if has_data { 2usize } else { 1usize };
    let qd = addr_of_mut!(CTRL_QTD[1]);
    let qs = addr_of_mut!(CTRL_QTD[si]);
    let q0a = qtd_addr(q0);
    let qda = qtd_addr(qd);
    let qsa = qtd_addr(qs);
    let dirn = if dir_in { TOK_IN } else { TOK_OUT };
    let status_pid = if dir_in { TOK_OUT } else { TOK_IN };
    // clear qTDs
    write_volatile(q0, ZQTD);
    write_volatile(qd, ZQTD);
    write_volatile(qs, ZQTD);
    // setup qTD -> data/status
    let first_next = if has_data { qda } else { qsa };
    fill_qtd(q0, first_next, first_next, TOK_SETUP | ((8u32) << 16) | (3 << 10) | TOK_ACTIVE, setup_buf);
    if has_data {
        fill_qtd(qd, qsa, qsa, dirn | ((len as u32) << 16) | (3 << 10) | TOK_ACTIVE | TOK_DTOGGLE, data as u32);
    }
    fill_qtd(qs, 1, 1, status_pid | (3 << 10) | TOK_ACTIVE | TOK_DTOGGLE, 0);
    // program control QH
    let cq = addr_of_mut!(CTRL_QH);
    setup_qh(cq, dev, 0, maxp, true, q0a);
    fence(Ordering::SeqCst);
    let mut t0 = ticks();
    let mut tok = 0u32;
    loop {
        tok = read_volatile(&(*(qtd_addr(qs) as *const Qtd)).0[2]);
        if tok & TOK_ACTIVE == 0 {
            break;
        }
        if ticks().wrapping_sub(t0) > 150 {
            loghex("ctrl timeout token", tok);
            return None;
        }
        core::hint::spin_loop();
    }
    if tok & TOK_ERR != 0 {
        loghex("ctrl error token", tok);
        return None;
    }
    if has_data && dir_in && len > 0 {
        let dtok = read_volatile(&(*(qtd_addr(qd) as *const Qtd)).0[2]);
        let rem = ((dtok >> 16) & 0x7FFF) as usize;
        if rem <= len {
            Some(len - rem)
        } else {
            Some(len)
        }
    } else {
        Some(0)
    }
}

unsafe fn ctrl_in_8(dev: u8, maxp: u8, bm: u8, req: u8, val: u16, idx: u16, out: *mut u8, len: usize) -> Option<usize> {
    let mut i = 0usize;
    while i < len {
        write_volatile(out.add(i), 0);
        i += 1;
    }
    ctrl(maxp, dev, bm, req, val, idx, out, len, true)
}

unsafe fn ctrl_nodata(dev: u8, maxp: u8, bm: u8, req: u8, val: u16, idx: u16) -> bool {
    ctrl(maxp, dev, bm, req, val, idx, core::ptr::null_mut(), 0, false).is_some()
}

unsafe fn parse_hid(n: usize) -> Option<(u8, u8, u8, u16, u8)> {
    let b = &*(addr_of!(XBUF.0) as *const [u8; 256]);
    if n < 9 || b[1] != 2 {
        return None;
    }
    let mut off = 9usize;
    let mut iface = 0u8;
    let mut proto = 0u8;
    let mut is_hid = false;
    while off + 2 <= n {
        let l = b[off] as usize;
        let t = b[off + 1];
        if l < 2 || off + l > n {
            break;
        }
        if t == 4 && l >= 9 {
            iface = b[off + 2];
            is_hid = b[off + 5] == 3 && b[off + 6] == 1;
            proto = b[off + 7];
        } else if t == 5 && l >= 7 && is_hid && (b[off + 2] & 0x80) != 0 && (b[off + 3] & 3) == 3 {
            let ep = b[off + 2] & 0x0F;
            let maxp = (b[off + 4] as u16) | ((b[off + 5] as u16) << 8);
            let interval = b[off + 6];
            return Some((iface, proto, ep, maxp.min(64), interval));
        }
        off += l;
    }
    None
}

unsafe fn setup_device(port: u8) -> bool {
    // Get first 8 bytes at address 0 (maxp0 high-speed control = 64)
    let dev0 = ctrl_in_8(0, 64, 0x80, 6, 0x0100, 0, addr_of_mut!(XBUF.0) as *mut u8, 8);
    if dev0.is_none() {
        log("get device8 failed");
        return false;
    }
    let addr = NEXT_ADDR;
    if !ctrl_nodata(0, 64, 0x00, 5, addr as u16, 0) {
        log("set address failed");
        return false;
    }
    NEXT_ADDR = NEXT_ADDR.wrapping_add(1).max(1);
    let mut maxp = 64u8;
    if ctrl_in_8(addr, maxp, 0x80, 6, 0x0100, 0, addr_of_mut!(XBUF.0) as *mut u8, 18).is_none() {
        log("get device18 failed");
        return false;
    }
    let b = &*(addr_of!(XBUF.0) as *const [u8; 256]);
    if b[7] != 0 {
        maxp = b[7];
    }
    if ctrl_in_8(addr, maxp, 0x80, 6, 0x0200, 0, addr_of_mut!(XBUF.0) as *mut u8, 9).is_none() {
        log("get cfg9 failed");
        return false;
    }
    let total = (b[2] as usize) | ((b[3] as usize) << 8);
    let total = total.min(200);
    let n = match ctrl_in_8(addr, maxp, 0x80, 6, 0x0200, 0, addr_of_mut!(XBUF.0) as *mut u8, total) {
        Some(v) => v,
        None => { log("get cfg failed"); return false; }
    };
    let (iface, proto, ep, ep_maxp, _interval) = match parse_hid(n) {
        Some(v) => v,
        None => { log("no hid iface"); return false; }
    };
    if !ctrl_nodata(addr, maxp, 0x00, 9, 1, 0) {
        log("set config failed");
        return false;
    }
    let _ = ctrl_nodata(addr, maxp, 0x21, 0x0B, 1, iface as u16);
    let _ = ctrl_nodata(addr, maxp, 0x21, 0x0A, 0, iface as u16);
    if proto != 1 && proto != 2 {
        loghex("unsupported hid proto", proto as u32);
        return false;
    }
    let qh = if proto == 1 {
        KBD_ON = true;
        KBD_DEV = addr;
        KBD_MAXP = ep_maxp as u8;
        KBD_TOGGLE = 0;
        KBD_ERR = 0;
        addr_of_mut!(KBD_QH)
    } else {
        MOUSE_ON = true;
        MOUSE_DEV = addr;
        MOUSE_MAXP = ep_maxp as u8;
        MOUSE_TOGGLE = 0;
        MOUSE_ERR = 0;
        addr_of_mut!(MOUSE_QH)
    };
    let qtd = if proto == 1 { addr_of_mut!(KBD_QTD) } else { addr_of_mut!(MOUSE_QTD) };
    let buf = if proto == 1 { addr_of_mut!(KBD_BUF.0) as *mut u8 } else { addr_of_mut!(MOUSE_BUF.0) as *mut u8 };
    let qa = qtd_addr(qtd);
    fill_qtd(qtd, 1, 1, TOK_IN | ((ep_maxp as u32) << 16) | (3 << 10) | TOK_ACTIVE, buf as u32);
    setup_qh(qh, addr, ep, ep_maxp as u8, false, qa);
    fence(Ordering::SeqCst);
    crate::console::puts("[ehci] device addr=");
    crate::put_num(addr as u64);
    crate::console::puts(" port=");
    crate::put_num(port as u64);
    crate::console::puts(" proto=");
    crate::put_num(proto as u64);
    crate::console::puts(" ep=");
    crate::put_num(ep as u64);
    crate::console::puts(" maxp=");
    crate::put_num(ep_maxp as u64);
    crate::console::puts("\n");
    true
}

pub fn init() {
    unsafe {
        if READY {
            return;
        }
        let (base, bus, dev) = match find() { Some(v) => v, None => return };
        let cmd = pr(bus, dev, 0x04);
        pw(bus, dev, 0x04, cmd | 0x6);
        BASE = base;
        let caplen = (rd32(base) & 0xFF) as u32;
        OP = base + caplen;
        let hcs = rd32(base + 4);
        let hcc = rd32(base + 8);
        let nports = hcs & 0xF;
        log("controller found");
        loghex("caplen", caplen);
        loghex("hcsparams", hcs);
        loghex("hccparams", hcc);
        // reset
        wr32(OP + USBCMD, CMD_HCRESET);
        delay_ms(10);
        let t0 = ticks();
        while rd32(OP + USBCMD) & CMD_HCRESET != 0 && ticks().wrapping_sub(t0) < 50 { }
        delay_ms(5);
        // init async QH chain (circular)
        let head = addr_of_mut!(ASYNC_HEAD);
        let cq = addr_of_mut!(CTRL_QH);
        let kq = addr_of_mut!(KBD_QH);
        let mq = addr_of_mut!(MOUSE_QH);
        write_volatile(head, ZQH);
        write_volatile(cq, ZQH);
        write_volatile(kq, ZQH);
        write_volatile(mq, ZQH);
        let ha = qh_addr(head);
        let ca = qh_addr(cq);
        let ka = qh_addr(kq);
        let ma = qh_addr(mq);
        write_volatile(&mut (*head).0[0], qh_link(ca));
        write_volatile(&mut (*head).0[1], 1 << 15); // H bit head
        write_volatile(&mut (*head).0[4], 1);
        write_volatile(&mut (*head).0[5], 1);
        write_volatile(&mut (*cq).0[0], qh_link(ka));
        write_volatile(&mut (*kq).0[0], qh_link(ma));
        write_volatile(&mut (*mq).0[0], qh_link(ha));
        write_volatile(&mut (*cq).0[4], 1);
        write_volatile(&mut (*cq).0[5], 1);
        write_volatile(&mut (*kq).0[4], 1);
        write_volatile(&mut (*kq).0[5], 1);
        write_volatile(&mut (*mq).0[4], 1);
        write_volatile(&mut (*mq).0[5], 1);
        wr32(OP + USBINTR, 0);
        wr32(OP + CONFIGFLAG, 1);
        wr32(OP + CTRLDSSEGMENT, 0);
        wr32(OP + PERIODICLISTBASE, 0);
        wr32(OP + ASYNCLISTADDR, ha);
        fence(Ordering::SeqCst);
        wr32(OP + USBCMD, CMD_ITC | CMD_ASE | CMD_RS);
        delay_ms(10);
        let mut st = 0u32;
        let t = ticks();
        loop {
            st = rd32(OP + USBSTS);
            if st & STS_HALT == 0 && st & STS_ASS != 0 {
                break;
            }
            if ticks().wrapping_sub(t) > 50 {
                break;
            }
            delay_ms(1);
        }
        loghex("usbsts", st);
        loghex("usbcmd", rd32(OP + USBCMD));
        READY = true;
        // scan root ports
        let mut p = 1u32;
        while p <= nports {
            let reg = OP + PORTSC + (p - 1) * 4;
            let mut v = rd32(reg);
            if v & PORT_PP == 0 {
                wr32(reg, v | PORT_PP | PORT_RWC);
                delay_ms(10);
                v = rd32(reg);
            }
            if v & PORT_CCS != 0 {
                loghex("port connect", (p << 16) | v);
                wr32(reg, (v & !PORT_RWC) | PORT_PP | PORT_RWC);
                delay_ms(5);
                v = rd32(reg);
                wr32(reg, (v & !PORT_RWC) | PORT_PP | PORT_RWC | PORT_PR);
                delay_ms(25);
                v = rd32(reg);
                wr32(reg, (v & !PORT_PR & !PORT_RWC) | PORT_PP | PORT_RWC);
                delay_ms(20);
                v = rd32(reg);
                let speed = (v >> 26) & 3;
                loghex("port reset", (p << 16) | speed << 8 | v);
                if v & PORT_CCS != 0 && v & PORT_PED != 0 {
                    setup_device(p as u8);
                    if KBD_ON && MOUSE_ON {
                        break;
                    }
                }
            }
            p += 1;
        }
        crate::console::puts("[ehci] ready kbd=");
        crate::put_num(KBD_ON as u64);
        crate::console::puts(" mouse=");
        crate::put_num(MOUSE_ON as u64);
        crate::console::puts("\n");
        log("init done");
    }
}

unsafe fn rearm_interrupt(proto: u8) {
    let (qh, qtd, buf, dev, maxp, toggle) = if proto == 1 {
        (addr_of_mut!(KBD_QH), addr_of_mut!(KBD_QTD), addr_of_mut!(KBD_BUF.0) as *mut u8, KBD_DEV, KBD_MAXP, KBD_TOGGLE)
    } else {
        (addr_of_mut!(MOUSE_QH), addr_of_mut!(MOUSE_QTD), addr_of_mut!(MOUSE_BUF.0) as *mut u8, MOUSE_DEV, MOUSE_MAXP, MOUSE_TOGGLE)
    };
    let qa = qtd_addr(qtd);
    let tok = TOK_IN | ((maxp as u32) << 16) | (3 << 10) | TOK_ACTIVE | (toggle & TOK_DTOGGLE);
    fill_qtd(qtd, 1, 1, tok, buf as u32);
    setup_qh(qh, dev, 1, maxp, false, qa);
    fence(Ordering::SeqCst);
}

unsafe fn poll_dev(proto: u8) {
    let (on, qtd, buf, maxp, togg) = if proto == 1 {
        (KBD_ON, addr_of_mut!(KBD_QTD), addr_of_mut!(KBD_BUF.0) as *mut u8, KBD_MAXP, &raw mut KBD_TOGGLE)
    } else {
        (MOUSE_ON, addr_of_mut!(MOUSE_QTD), addr_of_mut!(MOUSE_BUF.0) as *mut u8, MOUSE_MAXP, &raw mut MOUSE_TOGGLE)
    };
    if !on || maxp == 0 {
        return;
    }
    let tok = read_volatile(&(*qtd).0[2]);
    if tok & TOK_ACTIVE != 0 {
        return;
    }
    let err = tok & TOK_ERR != 0;
    if err {
        if proto == 1 {
            KBD_ERR += 1;
            if KBD_ERR <= 3 { loghex("kbd qtd error token", tok); }
        } else {
            MOUSE_ERR += 1;
            if MOUSE_ERR <= 3 { loghex("mouse qtd error token", tok); }
        }
    } else {
        let rem = ((tok >> 16) & 0x7FFF) as usize;
        let n = if rem <= maxp as usize { (maxp as usize) - rem } else { maxp as usize };
        let b = core::slice::from_raw_parts(buf as *const u8, n.max(3).min(8));
        if proto == 1 {
            crate::uhci::feed_kbd_report(b);
        } else {
            crate::uhci::feed_mouse_report(b, maxp);
        }
    }
    *togg ^= TOK_DTOGGLE;
    rearm_interrupt(proto);
}

pub fn poll() {
    unsafe {
        if !READY {
            return;
        }
        if KBD_ON { poll_dev(1); }
        if MOUSE_ON { poll_dev(2); }
    }
}

pub fn present() -> (bool, bool) { unsafe { (KBD_ON, MOUSE_ON) } }
pub fn mouse_present() -> bool { unsafe { MOUSE_ON } }
