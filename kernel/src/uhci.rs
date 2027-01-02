// wfOS x64 · UHCI 主机控制器 + USB HID 启动协议键盘/鼠标
// 仅支持 UHCI（USB 1.1，PCI class 0c/03/00）；轮询调度、单帧列表、最多 2 个 HID 设备（键盘+鼠标）。
// 支持根端口 USB Hub 及其下游一级 hub（最多两级）；不支持 EHCI/xHCI/等时/热插拔/多配置；HID 仅 boot protocol。
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{fence, Ordering};

const CMD: u16 = 0x00;
const STS: u16 = 0x02;
const INTR: u16 = 0x04;
const FRNUM: u16 = 0x06;
const FLBASE: u16 = 0x08;
const SOF: u16 = 0x0C;
const PORT1: u16 = 0x10;

const ACTIVE: u32 = 1 << 23;
const IOC: u32 = 1 << 24;
const CERR3: u32 = 3 << 27;
const ERRBITS: u32 = 0x007E_0000; // STALLED..BITSTUFF

const PID_IN: u8 = 0x69;
const PID_OUT: u8 = 0xE1;
const PID_SETUP: u8 = 0x2D;

#[repr(align(16))]
struct Qh([u32; 2]);
#[repr(align(16))]
#[derive(Clone, Copy)]
struct Td([u32; 4]);
#[repr(align(4096))]
struct Fl([u32; 1024]);
#[repr(align(16))]
struct B256([u8; 256]);
#[repr(align(16))]
struct B8([u8; 8]);
#[repr(align(16))]
struct B16([u8; 16]);

static mut FL: Fl = Fl([0; 1024]);
static mut QH_CTRL: Qh = Qh([0; 2]);
static mut QH_CTRL2: Qh = Qh([0; 2]);
static mut QH_KBD: Qh = Qh([0; 2]);
static mut QH_MOUSE: Qh = Qh([0; 2]);
static mut TDS: [Td; 40] = [Td([0; 4]); 40];
static mut KBD_TD: Td = Td([0; 4]);
static mut MOUSE_TD: Td = Td([0; 4]);
static mut SETUP: B8 = B8([0; 8]);
static mut DBUF: B256 = B256([0; 256]);
static mut KBD_BUF: B16 = B16([0; 16]);
static mut MOUSE_BUF: B16 = B16([0; 16]);

static mut BASE: u16 = 0;
static mut INITED: bool = false;
static mut KB_ON: bool = false;
static mut KB_ADDR: u8 = 0;
static mut KB_EP: u8 = 0;
static mut KB_MAXP: u8 = 0;
static mut KB_TOGGLE: u32 = 0;
static mut KB_PREV: [u8; 7] = [0; 7];
static mut MS_ON: bool = false;
static mut MS_ADDR: u8 = 0;
static mut MS_EP: u8 = 0;
static mut MS_MAXP: u8 = 0;
static mut MS_TOGGLE: u32 = 0;
static mut MS_BTN: u8 = 0;
static mut MS_RBTN: u8 = 0;
static mut MS_DX: i32 = 0;
static mut MS_DY: i32 = 0;
static mut MS_DZ: i32 = 0;
static mut KQ: [u8; 64] = [0; 64];
static mut KH: usize = 0;
static mut KT: usize = 0;
static mut KERR: u32 = 0;
static mut MERR: u32 = 0;
static mut CCTL: bool = false;
static mut KLOG: u32 = 0;
static mut MLOG: u32 = 0;
static mut NEXT_ADDR: u8 = 1;

fn outw(p: u16, v: u16) {
    unsafe { core::arch::asm!("out dx, ax", in("dx") p, in("ax") v, options(nomem, nostack)) }
}
fn inw(p: u16) -> u16 {
    let v: u16;
    unsafe { core::arch::asm!("in ax, dx", in("dx") p, out("ax") v, options(nomem, nostack)) }
    v
}
fn outl(p: u16, v: u32) {
    unsafe { core::arch::asm!("out dx, eax", in("dx") p, in("eax") v, options(nomem, nostack)) }
}
fn inl(p: u16) -> u32 {
    let v: u32;
    unsafe { core::arch::asm!("in eax, dx", in("dx") p, out("eax") v, options(nomem, nostack)) }
    v
}
fn pr(bus: u32, dev: u32, off: u32) -> u32 {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (off & 0xFC);
    unsafe {
        outl(0xCF8, a);
        inl(0xCFC)
    }
}
fn pw(bus: u32, dev: u32, off: u32, v: u32) {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (off & 0xFC);
    unsafe {
        outl(0xCF8, a);
        outl(0xCFC, v);
    }
}

fn log(s: &str) {
    crate::console::puts("[uhci] ");
    crate::console::puts(s);
    crate::console::puts("\n");
}
fn loghex(m: &str, v: u32) {
    crate::console::puts("[uhci] ");
    crate::console::puts(m);
    crate::console::puts("=0x");
    unsafe { crate::put_hex(v as u64) };
    crate::console::puts("\n");
}
fn delay_ms(ms: u64) {
    crate::arch::wait_ticks((ms + 9) / 10);
}

fn find() -> Option<(u16, u32, u32)> {
    let mut bus = 0u32;
    while bus < 16 {
        let mut dev = 0u32;
        while dev < 32 {
            let id = pr(bus, dev, 0);
            if id & 0xFFFF != 0xFFFF {
                let cls = pr(bus, dev, 0x08);
                let class = (cls >> 24) & 0xFF;
                let sub = (cls >> 16) & 0xFF;
                let pi = (cls >> 8) & 0xFF;
                if class == 0x0C && sub == 0x03 && pi == 0x00 {
                    let bar4 = pr(bus, dev, 0x20);
                    if bar4 & 1 != 0 {
                        return Some(((bar4 & !3) as u16, bus, dev));
                    }
                }
            }
            dev += 1;
        }
        bus += 1;
    }
    None
}

fn token(pid: u8, addr: u8, ep: u8, toggle: u32, len: usize) -> u32 {
    (pid as u32)
        | ((addr as u32) << 8)
        | ((ep as u32) << 15)
        | ((toggle & 1) << 19)
        | ((((len.wrapping_sub(1)) & 0x7FF) as u32) << 21)
}

unsafe fn write_td(td: *mut u32, link: u32, status: u32, tok: u32, buf: u32) {
    write_volatile(td, link);
    write_volatile(td.add(1), status);
    write_volatile(td.add(2), tok);
    write_volatile(td.add(3), buf);
}

unsafe fn wait_td(td: *const u32, spin: u32) -> bool {
    let mut i = 0u32;
    while i < spin {
        if read_volatile(td.add(1)) & ACTIVE == 0 {
            return true;
        }
        i += 1;
    }
    false
}

/// 同步控制传输（仅用于枚举与 HID 设置）。UHCI 每个 TD 只发一个 USB 包，数据段按 maxp 分片。
unsafe fn control(addr: u8, bm: u8, req: u8, val: u16, idx: u16, buf: *mut u8, len: usize, dir_in: bool, maxp: usize) -> Option<usize> {
    if maxp < 8 || maxp > 64 {
        return None;
    }
    let nd = if len == 0 { 0 } else { (len + maxp - 1) / maxp };
    if nd > 30 {
        return None;
    }
    SETUP.0[0] = bm;
    SETUP.0[1] = req;
    SETUP.0[2] = val as u8;
    SETUP.0[3] = (val >> 8) as u8;
    SETUP.0[4] = idx as u8;
    SETUP.0[5] = (idx >> 8) as u8;
    SETUP.0[6] = len as u8;
    SETUP.0[7] = (len >> 8) as u8;
    let setup_addr = addr_of!(SETUP) as u32;
    let buf_addr = buf as u32;
    let td = addr_of_mut!(TDS) as *mut u32;
    let setup_td = td;
    let stat_td = td.add((nd + 1) * 4);
    let setup_link = if nd > 0 { td.add(4) as u32 } else { stat_td as u32 };
    write_td(setup_td, setup_link, ACTIVE | CERR3, token(PID_SETUP, addr, 0, 0, 8), setup_addr);
    let stat_pid = if dir_in { PID_OUT } else { PID_IN };
    let data_pid = if dir_in { PID_IN } else { PID_OUT };
    let mut i = 0usize;
    while i < nd {
        let cur = td.add((1 + i) * 4);
        let next = if i + 1 < nd { td.add((2 + i) * 4) as u32 } else { stat_td as u32 };
        let off = i * maxp;
        let chunk = (len - off).min(maxp);
        let toggle = if i % 2 == 0 { 1u32 } else { 0u32 };
        write_td(cur, next, ACTIVE | CERR3, token(data_pid, addr, 0, toggle, chunk), buf_addr + off as u32);
        i += 1;
    }
    write_td(stat_td, 1, ACTIVE | CERR3 | IOC, token(stat_pid, addr, 0, 1, 0), 0);
    let use2 = CCTL;
    CCTL = !CCTL;
    let qhp: *mut u32 = if use2 { addr_of_mut!(QH_CTRL2) as *mut u32 } else { addr_of_mut!(QH_CTRL) as *mut u32 };
    let other: *mut u32 = if use2 { addr_of_mut!(QH_CTRL) as *mut u32 } else { addr_of_mut!(QH_CTRL2) as *mut u32 };
    write_volatile(other.add(1), 1);
    write_volatile(qhp.add(1), setup_td as u32);
    fence(Ordering::SeqCst);
    let ok = wait_td(stat_td, 300_000_000);
    // 等控制器把 QH.element 推进到 TERM（避免与硬件回写 QH 竞态）
    let qhe = qhp.add(1);
    let mut qs = 0u32;
    while ok && read_volatile(qhe) != 1 && qs < 50_000_000 {
        qs += 1;
    }
    let mut err = 0u32;
    let mut actual = 0usize;
    if ok {
        err |= read_volatile(setup_td.add(1)) & ERRBITS;
        err |= read_volatile(stat_td.add(1)) & ERRBITS;
        let mut j = 0usize;
        while j < nd {
            let ds = read_volatile(td.add((1 + j) * 4 + 1));
            err |= ds & ERRBITS;
            if dir_in {
                actual += ((ds.wrapping_add(1)) & 0x7FF) as usize;
            }
            j += 1;
        }
    }
    if !dir_in || len == 0 {
        actual = len;
    }
    if read_volatile(qhe) != 1 {
        write_volatile(qhe, 1);
    }
    fence(Ordering::SeqCst);
    if !ok {
        crate::console::puts("[uhci] ctrl timeout td0=0x");
        unsafe { crate::put_hex(read_volatile(setup_td.add(1)) as u64) };
        crate::console::puts(" tdN=0x");
        unsafe { crate::put_hex(read_volatile(stat_td.add(1)) as u64) };
        crate::console::puts(" qhe=0x");
        unsafe { crate::put_hex(read_volatile(qhp.add(1)) as u64) };
        crate::console::puts(" fl=0x");
        unsafe { crate::put_hex(inl(BASE + FLBASE) as u64) };
        crate::console::puts(" fr=0x");
        unsafe { crate::put_hex(inw(BASE + FRNUM) as u64) };
        crate::console::puts(" cmd=0x");
        unsafe { crate::put_hex(inw(BASE + CMD) as u64) };
        crate::console::puts(" sts=0x");
        unsafe { crate::put_hex(inw(BASE + STS) as u64) };
        crate::console::puts(" td=0x");
        unsafe { crate::put_hex(setup_td as u64) };
        crate::console::puts("\n");
        return None;
    }
    if err != 0 {
        loghex("control error", err);
        return None;
    }
    Some(actual.min(len))
}

unsafe fn ctrl_in(addr: u8, bm: u8, req: u8, val: u16, idx: u16, len: usize, maxp: usize) -> Option<usize> {
    let p = addr_of_mut!(DBUF) as *mut u8;
    let mut i = 0usize;
    while i < len {
        write_volatile(p.add(i), 0);
        i += 1;
    }
    control(addr, bm, req, val, idx, p, len, true, maxp)
}
unsafe fn ctrl_nodata(addr: u8, bm: u8, req: u8, val: u16, idx: u16, maxp: usize) -> bool {
    // 无数据控制：IN 请求状态阶段为 OUT，OUT 请求状态阶段为 IN
    let din = bm & 0x80 != 0;
    control(addr, bm, req, val, idx, core::ptr::null_mut(), 0, din, maxp).is_some()
}

unsafe fn arm_int(td: *mut u32, qh: *mut u32, addr: u8, ep: u8, maxp: u8, toggle: u32, buf: *const u8) {
    write_td(td, 1, ACTIVE | CERR3 | IOC, token(PID_IN, addr, ep, toggle, maxp as usize), buf as u32);
    write_volatile(qh.add(1), td as u32);
    fence(Ordering::SeqCst);
}

unsafe fn setup_port(base: u16, port: usize) -> bool {
    let p = base + PORT1 + (port as u16) * 2;
    let mut st = inw(p);
    if st & 1 == 0 {
        return false;
    }
    loghex("port before", st as u32);
    if st & 4 == 0 || st & 0x0200 != 0 {
        outw(p, (st & !0x000A) | 0x0200);
        delay_ms(70);
        let cur = inw(p);
        outw(p, (cur & !0x0200) | 0x000A);
        delay_ms(15);
    }
    st = inw(p);
    if st & 4 == 0 {
        outw(p, st | 0x000C);
        delay_ms(15);
        st = inw(p);
    }
    loghex("port after", st as u32);
    st & 4 != 0
}

struct HidInfo {
    iface: u8,
    ep: u8,
    maxp: u8,
    proto: u8,
}

unsafe fn parse_hid_config(n: usize) -> Option<HidInfo> {
    let b = core::slice::from_raw_parts(addr_of!(DBUF) as *const u8, n);
    if n < 9 || b[1] != 2 {
        return None;
    }
    let mut off = 9usize;
    let mut cur_iface: u8 = 0;
    let mut is_hid = false;
    let mut proto = 0u8;
    while off + 2 <= n {
        let l = b[off] as usize;
        let t = b[off + 1];
        if l < 2 || off + l > n {
            break;
        }
        if t == 4 && l >= 9 {
            cur_iface = b[off + 2];
            is_hid = b[off + 5] == 3 && b[off + 6] == 1;
            proto = b[off + 7];
            crate::console::puts("[uhci] iface cls/sub/proto=");
            unsafe { crate::put_hex(b[off + 5] as u64) };
            crate::console::puts("/");
            unsafe { crate::put_hex(b[off + 6] as u64) };
            crate::console::puts("/");
            unsafe { crate::put_hex(b[off + 7] as u64) };
            crate::console::puts("\n");
        } else if t == 5 && l >= 7 && is_hid && (b[off + 2] & 0x80) != 0 && (b[off + 3] & 3) == 3 {
            let maxp = (b[off + 4] as u16 | ((b[off + 5] as u16) << 8)) as u8;
            crate::console::puts("[uhci] hid ep=");
            unsafe { crate::put_hex((b[off + 2] & 0x0F) as u64) };
            crate::console::puts(" maxp=");
            unsafe { crate::put_hex(maxp as u64) };
            crate::console::puts("\n");
            return Some(HidInfo { iface: cur_iface, ep: b[off + 2] & 0x0F, maxp, proto });
        }
        off += l;
    }
    None
}

pub fn init() {
    unsafe {
        if INITED {
            return;
        }
        let (base, bus, dev) = match find() {
            Some(x) => x,
            None => return,
        };
        BASE = base;
        let cmd = pr(bus, dev, 0x04);
        pw(bus, dev, 0x04, cmd | 0x5);
        loghex("io base", base as u32);

        // 停控制器并复位
        outw(base + CMD, 0);
        delay_ms(20);
        outw(base + CMD, 0x0002);
        let t0 = read_volatile(&raw const crate::arch::TICKS);
        while inw(base + CMD) & 2 != 0 {
            if read_volatile(&raw const crate::arch::TICKS).wrapping_sub(t0) > 30 {
                break;
            }
        }
        outw(base + STS, 0xFFFF);
        outw(base + INTR, 0);

        // 帧列表 + 3 个 QH：控制 / 键盘中断 / 鼠标中断
        let ctrl = addr_of_mut!(QH_CTRL) as u32;
        let kbd = addr_of_mut!(QH_KBD) as u32;
        let mouse = addr_of_mut!(QH_MOUSE) as u32;
    let ctrl2 = addr_of_mut!(QH_CTRL2) as u32;
    write_volatile((addr_of_mut!(QH_CTRL) as *mut u32).add(0), ctrl2 | 2);
    write_volatile((addr_of_mut!(QH_CTRL) as *mut u32).add(1), 1);
    write_volatile((addr_of_mut!(QH_CTRL2) as *mut u32).add(0), kbd | 2);
    write_volatile((addr_of_mut!(QH_CTRL2) as *mut u32).add(1), 1);
        write_volatile((addr_of_mut!(QH_KBD) as *mut u32).add(0), mouse | 2);
        write_volatile((addr_of_mut!(QH_KBD) as *mut u32).add(1), 1);
        write_volatile((addr_of_mut!(QH_MOUSE) as *mut u32).add(0), 1);
        write_volatile((addr_of_mut!(QH_MOUSE) as *mut u32).add(1), 1);
        let fl = addr_of_mut!(FL) as *mut u32;
        let mut i = 0usize;
        while i < 1024 {
            write_volatile(fl.add(i), ctrl | 2);
            i += 1;
        }
        outl(base + FLBASE, addr_of!(FL) as u32);
        outw(base + SOF, 64);
        outw(base + CMD, 0x00C1); // RS | CF | MAXP=64
        fence(Ordering::SeqCst);
        delay_ms(25);
        let sts = inw(base + STS);
        loghex("usbsts", sts as u32);
        if sts & 0x20 != 0 {
            log("controller halted");
            return;
        }
        INITED = true;

        // 枚举两个根端口（支持 USB Hub 级联）
        NEXT_ADDR = 1;
        let mut port = 0usize;
        while port < 2 {
            if setup_port(base, port) {
                enumerate_at(0);
            }
            port += 1;
        }
        if KB_ON || MS_ON {
            crate::pci::mark_bound(bus as u8, dev as u8, 0, crate::pci::DRV_UHCI);
        } else {
            log("no HID device found");
        }
    }
}

unsafe fn take_addr() -> u8 {
    let a = NEXT_ADDR;
    if a < 120 {
        NEXT_ADDR += 1;
    }
    a
}

/// 枚举当前总线上地址 0（或 0..4）的设备：取描述符、SET_ADDRESS、读配置；
/// HID 则挂中断端点，Hub 则配置其下游端口并递归枚举。
unsafe fn enumerate_at(depth: u8) -> bool {
    let mut cur = 0u8;
    let mut probed = false;
    while cur <= 4 {
        if ctrl_in(cur, 0x80, 0x06, 0x0100, 0, 8, 8).is_some() {
            probed = true;
            break;
        }
        cur += 1;
    }
    if !probed {
        log("no USB device at addr 0..4");
        return false;
    }
    let n8 = match ctrl_in(cur, 0x80, 0x06, 0x0100, 0, 8, 8) {
        Some(v) => v,
        None => { log("get device descriptor(8) failed"); return false; }
    };
    if n8 < 8 {
        log("short device descriptor(8)");
        return false;
    }
    let maxp0 = core::slice::from_raw_parts(addr_of!(DBUF) as *const u8, 8)[7] as usize;
    if maxp0 < 8 || maxp0 > 64 {
        loghex("bad bMaxPacketSize0", maxp0 as u32);
        return false;
    }
    let addr = take_addr();
    if !ctrl_nodata(cur, 0x00, 0x05, addr as u16, 0, 8) {
        loghex("set address failed", addr as u32);
        return false;
    }
    delay_ms(10);
    let n = match ctrl_in(addr, 0x80, 0x06, 0x0100, 0, 18, maxp0) {
        Some(v) => v,
        None => { log("get device descriptor failed"); return false; }
    };
    if n < 18 {
        log("short device descriptor");
        return false;
    }
    let (vid, pid, cls) = {
        let b = core::slice::from_raw_parts(addr_of!(DBUF) as *const u8, n);
        (b[8] as u16 | ((b[9] as u16) << 8), b[10] as u16 | ((b[11] as u16) << 8), b[4])
    };
    crate::console::puts("[uhci] device addr=");
    crate::put_num(addr as u64);
    crate::console::puts(" vid:pid=");
    crate::put_hex(vid as u64);
    crate::console::puts(":");
    crate::put_hex(pid as u64);
    crate::console::puts(" class=");
    crate::put_hex(cls as u64);
    crate::console::puts(" depth=");
    crate::put_num(depth as u64);
    crate::console::puts("\n");

    let n9 = match ctrl_in(addr, 0x80, 0x06, 0x0200, 0, 9, maxp0) {
        Some(v) => v,
        None => { log("get config header failed"); return false; }
    };
    if n9 < 9 {
        log("short config header");
        return false;
    }
    let total = {
        let hb = core::slice::from_raw_parts(addr_of!(DBUF) as *const u8, 9);
        ((hb[2] as usize) | ((hb[3] as usize) << 8)).min(128).max(9)
    };
    let cn = match ctrl_in(addr, 0x80, 0x06, 0x0200, 0, total, maxp0) {
        Some(v) => v,
        None => { log("get config failed"); return false; }
    };
    if cls == 9 {
        if depth >= 2 {
            log("hub chain deeper than 2, skipped");
            return false;
        }
        if !ctrl_nodata(addr, 0x00, 0x09, 1, 0, maxp0) {
            log("hub set configuration failed");
            return false;
        }
        return config_hub(addr, maxp0, depth);
    }
    if let Some(h) = parse_hid_config(cn) {
        if !ctrl_nodata(addr, 0x00, 0x09, 1, 0, maxp0) {
            log("set configuration failed");
            return false;
        }
        let _ = ctrl_nodata(addr, 0x21, 0x0B, 0, h.iface as u16, maxp0); // SET_PROTOCOL(boot)
        let _ = ctrl_nodata(addr, 0x21, 0x0A, 0, h.iface as u16, maxp0); // SET_IDLE(0)
        if h.proto == 1 && !KB_ON {
            KB_ON = true;
            KB_ADDR = addr;
            KB_EP = h.ep;
            KB_MAXP = h.maxp.min(8);
            KB_TOGGLE = 0;
            KB_PREV = [0; 7];
            arm_int(addr_of_mut!(KBD_TD) as *mut u32, addr_of_mut!(QH_KBD) as *mut u32, addr, h.ep, KB_MAXP, 0, addr_of!(KBD_BUF) as *const u8);
            log("HID keyboard ready");
            return true;
        } else if h.proto == 2 && !MS_ON {
            MS_ON = true;
            MS_ADDR = addr;
            MS_EP = h.ep;
            MS_MAXP = h.maxp.min(8);
            MS_TOGGLE = 0;
            arm_int(addr_of_mut!(MOUSE_TD) as *mut u32, addr_of_mut!(QH_MOUSE) as *mut u32, addr, h.ep, MS_MAXP, 0, addr_of!(MOUSE_BUF) as *const u8);
            log("HID mouse ready");
            return true;
        }
        log("HID device ignored (slot already used or unsupported protocol)");
        return false;
    }
    log("unrecognized USB device (not HID/hub)");
    false
}

/// 配置 Hub：读 hub descriptor，逐个端口复位/使能并枚举下游设备。
unsafe fn config_hub(addr: u8, maxp0: usize, depth: u8) -> bool {
    let hn = match ctrl_in(addr, 0xA0, 0x06, 0x2900, 0, 16, maxp0) {
        Some(v) => v,
        None => { log("get hub descriptor failed"); return false; }
    };
    if hn < 7 {
        log("short hub descriptor");
        return false;
    }
    let (nports, pwr) = {
        let b = core::slice::from_raw_parts(addr_of!(DBUF) as *const u8, hn);
        (b[2] as usize, b[5] as usize)
    };
    loghex("hub ports", nports as u32);
    delay_ms(((pwr as u64) * 2 + 20).min(200));
    let mut found = false;
    let mut p = 1usize;
    while p <= nports && p <= 8 {
        let _ = ctrl_nodata(addr, 0x23, 0x03, 8, p as u16, 8); // SET_FEATURE PORT_POWER
        let st0 = match ctrl_in(addr, 0xA3, 0x00, 0, p as u16, 4, 8) {
            Some(v) => v,
            None => { log("get hub port status failed"); p += 1; continue; }
        };
        let s0 = {
            let b = core::slice::from_raw_parts(addr_of!(DBUF) as *const u8, st0);
            (b[0] as u16) | ((b[1] as u16) << 8)
        };
        if s0 & 1 != 0 {
            let _ = ctrl_nodata(addr, 0x23, 0x03, 4, p as u16, 8); // SET_FEATURE PORT_RESET
            delay_ms(60);
            let st1 = match ctrl_in(addr, 0xA3, 0x00, 0, p as u16, 4, 8) {
                Some(v) => v,
                None => { log("get hub port status(2) failed"); p += 1; continue; }
            };
            let s1 = {
                let b = core::slice::from_raw_parts(addr_of!(DBUF) as *const u8, st1);
                (b[0] as u16) | ((b[1] as u16) << 8)
            };
            if s1 & 2 != 0 {
                let _ = ctrl_nodata(addr, 0x23, 0x01, 16, p as u16, 8); // CLEAR C_CONNECTION
                let _ = ctrl_nodata(addr, 0x23, 0x01, 20, p as u16, 8); // CLEAR C_RESET
                delay_ms(15);
                loghex("hub port device", p as u32);
                if enumerate_at(depth + 1) {
                    found = true;
                }
            } else {
                loghex("hub port not enabled", p as u32);
            }
        }
        p += 1;
    }
    found
}

fn kq_push(sc: u8) {
    unsafe {
        let nh = (KT + 1) % KQ.len();
        if nh != KH {
            KQ[KT] = sc;
            KT = nh;
        }
    }
}

/// HID usage → PS/2 set-1 扫描码（第二项 true 表示需要 0xE0 前缀）。
fn hid_map(u: u8) -> Option<(bool, u8)> {
    const L: [u8; 26] = [
        0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32,
        0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14, 0x16, 0x2F, 0x11, 0x2D, 0x15, 0x2C,
    ];
    match u {
        0x04..=0x1D => Some((false, L[(u - 0x04) as usize])),
        0x1E..=0x27 => Some((false, 0x02 + (u - 0x1E))),
        0x28 => Some((false, 0x1C)), // Enter
        0x29 => Some((false, 0x01)), // Esc
        0x2A => Some((false, 0x0E)), // Backspace
        0x2B => Some((false, 0x0F)), // Tab
        0x2C => Some((false, 0x39)), // Space
        0x2D => Some((false, 0x0C)), // -
        0x2E => Some((false, 0x0D)), // =
        0x2F => Some((false, 0x1A)), // [
        0x30 => Some((false, 0x1B)), // ]
        0x31 => Some((false, 0x2B)), // backslash
        0x33 => Some((false, 0x27)), // ;
        0x34 => Some((false, 0x28)), // '
        0x35 => Some((false, 0x29)), // `
        0x36 => Some((false, 0x33)), // ,
        0x37 => Some((false, 0x34)), // .
        0x38 => Some((false, 0x35)), // /
        0x39 => Some((false, 0x3A)), // CapsLock
        0x3A..=0x43 => Some((false, 0x3B + (u - 0x3A))),
        0x44 => Some((false, 0x57)), // F11
        0x45 => Some((false, 0x58)), // F12
        0x49 => Some((true, 0x52)),  // Insert
        0x4A => Some((true, 0x47)),  // Home
        0x4B => Some((true, 0x49)),  // PageUp
        0x4C => Some((true, 0x53)),  // Delete
        0x4D => Some((true, 0x4F)),  // End
        0x4E => Some((true, 0x51)),  // PageDown
        0x4F => Some((true, 0x4D)),  // Right
        0x50 => Some((true, 0x4B)),  // Left
        0x51 => Some((true, 0x50)),  // Down
        0x52 => Some((true, 0x48)),  // Up
        _ => None,
    }
}

fn emit(ext: bool, sc: u8, release: bool) {
    if ext {
        kq_push(0xE0);
    }
    kq_push(if release { sc | 0x80 } else { sc });
}

fn mod_map(bit: u8) -> Option<(bool, u8)> {
    match bit {
        0 => Some((false, 0x1D)), // LCtrl
        1 => Some((false, 0x2A)), // LShift
        2 => Some((false, 0x38)), // LAlt
        3 => Some((true, 0x5B)),  // LGUI
        4 => Some((true, 0x1D)),  // RCtrl
        5 => Some((false, 0x36)), // RShift
        6 => Some((true, 0x38)),  // RAlt
        7 => Some((true, 0x5C)),  // RGUI（内核暂不识别 0x5C，忽略即可）
        _ => None,
    }
}

unsafe fn kbd_report(b: &[u8]) {
    if b.len() < 8 {
        return;
    }
    let cur = [b[0], b[2], b[3], b[4], b[5], b[6], b[7]];
    if b[2] == 0x01 {
        return; // rollover error
    }
    let prev = KB_PREV;
    if prev == cur {
        return;
    }
    if KLOG < 24 {
        KLOG += 1;
        crate::desktop::slog("[uhci] key report mod=");
        crate::desktop::sloghex(cur[0] as u64);
        crate::desktop::slog(" keys=");
        crate::desktop::sloghex(cur[1] as u64);
        crate::desktop::slog(",");
        crate::desktop::sloghex(cur[2] as u64);
        crate::desktop::slog(",");
        crate::desktop::sloghex(cur[3] as u64);
        crate::desktop::slog("\n");
    }
    let mut bit = 0u8;
    while bit < 8 {
        let was = prev[0] & (1 << bit) != 0;
        let now = cur[0] & (1 << bit) != 0;
        if was != now {
            if let Some((ext, sc)) = mod_map(bit) {
                emit(ext, sc, !now);
            }
        }
        bit += 1;
    }
    // 释放旧键
    let mut i = 1usize;
    while i < 7 {
        let u = prev[i];
        if u != 0 && !cur[1..7].contains(&u) {
            if let Some((ext, sc)) = hid_map(u) {
                emit(ext, sc, true);
            }
        }
        i += 1;
    }
    // 按下新键
    let mut i = 1usize;
    while i < 7 {
        let u = cur[i];
        if u != 0 && !prev[1..7].contains(&u) {
            if let Some((ext, sc)) = hid_map(u) {
                emit(ext, sc, false);
            }
        }
        i += 1;
    }
    KB_PREV = cur;
}

unsafe fn mouse_report(b: &[u8], maxp: u8) {
    if b.len() < 3 {
        return;
    }
    MS_BTN = b[0];
    MS_DX += b[1] as i8 as i32;
    MS_DY += b[2] as i8 as i32;
    if maxp >= 4 && b.len() >= 4 {
        MS_DZ += b[3] as i8 as i32;
    }
    if MLOG < 8 && (b[0] != 0 || b[1] != 0 || b[2] != 0 || b[3] != 0) {
        MLOG += 1;
        crate::desktop::slog("[uhci] mouse report btn=");
        crate::desktop::sloghex(b[0] as u64);
        crate::desktop::slog(" dx=");
        crate::desktop::sloghex(b[1] as u64);
        crate::desktop::slog(" dy=");
        crate::desktop::sloghex(b[2] as u64);
        crate::desktop::slog(" wheel=");
        crate::desktop::sloghex(if b.len() >= 4 { b[3] as u64 } else { 0 });
        crate::desktop::slog("\n");
    }
}

pub unsafe fn feed_kbd_report(b: &[u8]) { kbd_report(b); }
pub unsafe fn feed_mouse_report(b: &[u8], maxp: u8) { mouse_report(b, maxp); }

/// 由桌面输入循环调用：轮询中断 TD，生成键码队列与鼠标累计量。
pub fn poll() {
    crate::xhci::poll();
    crate::ehci::poll();
    unsafe {
        if !INITED {
            return;
        }
        if KB_ON {
            let td = addr_of_mut!(KBD_TD) as *mut u32;
            let st = read_volatile(td.add(1));
            if st & ACTIVE == 0 {
                let err = st & ERRBITS;
                if err != 0 {
                    KERR += 1;
                    if KERR <= 3 {
                        loghex("kbd transfer error", err);
                    }
                } else {
                    let n = (((st.wrapping_add(1)) & 0x7FF) as usize).min(KB_MAXP as usize).min(8);
                    let b = core::slice::from_raw_parts(addr_of!(KBD_BUF) as *const u8, n);
                    kbd_report(b);
                }
                KB_TOGGLE ^= 1;
                arm_int(td, addr_of_mut!(QH_KBD) as *mut u32, KB_ADDR, KB_EP, KB_MAXP, KB_TOGGLE, addr_of!(KBD_BUF) as *const u8);
            }
        }
        if MS_ON {
            let td = addr_of_mut!(MOUSE_TD) as *mut u32;
            let st = read_volatile(td.add(1));
            if st & ACTIVE == 0 {
                let err = st & ERRBITS;
                if err != 0 {
                    MERR += 1;
                    if MERR <= 3 {
                        loghex("mouse transfer error", err);
                    }
                } else {
                    let n = (((st.wrapping_add(1)) & 0x7FF) as usize).min(MS_MAXP as usize).min(8);
                    let b = core::slice::from_raw_parts(addr_of!(MOUSE_BUF) as *const u8, n);
                    mouse_report(b, MS_MAXP);
                }
                MS_TOGGLE ^= 1;
                arm_int(td, addr_of_mut!(QH_MOUSE) as *mut u32, MS_ADDR, MS_EP, MS_MAXP, MS_TOGGLE, addr_of!(MOUSE_BUF) as *const u8);
            }
        }
    }
}

pub fn next_key() -> Option<u8> {
    unsafe {
        if KH == KT {
            return None;
        }
        let v = KQ[KH];
        KH = (KH + 1) % KQ.len();
        Some(v)
    }
}

pub fn take_mouse() -> Option<(i32, i32, bool, bool, i32)> {
    unsafe {
        if !MS_ON && !crate::xhci::mouse_present() && !crate::ehci::mouse_present() {
            return None;
        }
        let dx = MS_DX;
        let dy = MS_DY;
        let dz = MS_DZ;
        let btn = MS_BTN;
        let changed = dx != 0 || dy != 0 || dz != 0 || btn != MS_RBTN;
        MS_DX = 0;
        MS_DY = 0;
        MS_DZ = 0;
        MS_RBTN = btn;
        if changed {
            Some((dx, dy, btn & 1 != 0, btn & 2 != 0, dz))
        } else {
            None
        }
    }
}

pub fn hid_present() -> (bool, bool) {
    unsafe {
        let (xk, xm) = crate::xhci::present();
        let (ek, em) = crate::ehci::present();
        (KB_ON || xk || ek, MS_ON || xm || em)
    }
}
