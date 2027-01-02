// wfOS x64 · xHCI 主机控制器 + USB HID boot 键盘/鼠标（QEMU qemu-xhci）
// 轮询事件环；支持根端口 USB2 全速设备枚举/控制传输/中断 IN；环形回绕未做（大环）。
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{fence, Ordering};

const CAP: u32 = 0x00;
const OP_USBCMD: u32 = 0x00;
const OP_USBSTS: u32 = 0x04;
const OP_CRCR: u32 = 0x18;
const OP_DCBAAP: u32 = 0x30;
const OP_CONFIG: u32 = 0x38;
const RT_IR0: u32 = 0x20;
const IR_IMAN: u32 = 0x00;
const IR_IMOD: u32 = 0x04;
const IR_ERSTSZ: u32 = 0x08;
const IR_ERSTBA: u32 = 0x10;
const IR_ERDP: u32 = 0x18;

#[derive(Clone, Copy)]
struct Trb([u32; 4]);
const ZT: Trb = Trb([0; 4]);

#[repr(align(64))]
struct Dcbaa([u64; 32]);
static mut DCBAA: Dcbaa = Dcbaa([0; 32]);

#[repr(align(64))]
struct Ctx([u32; 256]);
static mut INPUT_CTX: Ctx = Ctx([0; 256]);
static mut DEV_CTX: [Ctx; 2] = [Ctx([0; 256]), Ctx([0; 256])];

#[repr(align(64))]
struct Ring64([Trb; 64]);
#[repr(align(64))]
struct Ring128([Trb; 128]);
static mut CMD_RING: Ring64 = Ring64([ZT; 64]);
static mut CTRL_RINGS: [Ring64; 2] = [Ring64([ZT; 64]), Ring64([ZT; 64])];
static mut EP_RINGS: [Ring128; 2] = [Ring128([ZT; 128]), Ring128([ZT; 128])];
#[repr(align(64))]
struct EvtRing([Trb; 64]);
static mut EVT_RING: EvtRing = EvtRing([ZT; 64]);
#[repr(align(64))]
struct Erst([u32; 4]);
static mut ERST: Erst = Erst([0; 4]);

static mut XBUF: [u8; 256] = [0; 256];
static mut HID_BUF: [[u8; 16]; 2] = [[0; 16], [0; 16]];

#[derive(Clone, Copy)]
struct Dev {
    slot: u8,
    port: u8,
    speed: u8,
    maxp0: u8,
    proto: u8,
    active: bool,
    ctrl_idx: usize,
    ctrl_cyc: bool,
    ep_idx: usize,
    ep_cyc: bool,
    armed: bool,
    ep_maxp: u8,
}
const ZDEV: Dev = Dev {
    slot: 0, port: 0, speed: 0, maxp0: 0, proto: 0, active: false,
    ctrl_idx: 0, ctrl_cyc: true, ep_idx: 0, ep_cyc: true, armed: false, ep_maxp: 0,
};
static mut DEVS: [Dev; 2] = [ZDEV; 2];
static mut ND: usize = 0;

static mut MMIO: u32 = 0;
static mut OP: u32 = 0;
static mut RT: u32 = 0;
static mut DB: u32 = 0;
static mut CSZ: bool = false;
static mut CMD_IDX: usize = 0;
static mut CMD_CYC: bool = true;
static mut EVT_IDX: usize = 0;
static mut EVT_CYC: bool = true;
static mut MAX_PORTS: u32 = 0;
static mut READY: bool = false;
static mut KBD_ON: bool = false;
static mut MOUSE_ON: bool = false;

fn rd32(a: u32) -> u32 { unsafe { read_volatile(a as *const u32) } }
fn wr32(a: u32, v: u32) { unsafe { write_volatile(a as *mut u32, v) } }
fn rd64(a: u32) -> u64 {
    (rd32(a) as u64) | ((rd32(a + 4) as u64) << 32)
}
fn wr64(a: u32, v: u64) {
    wr32(a, v as u32);
    wr32(a + 4, (v >> 32) as u32);
}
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
fn log(s: &str) { crate::console::puts("[xhci] "); crate::console::puts(s); crate::console::puts("\n"); }
fn loghex(m: &str, v: u64) {
    crate::console::puts("[xhci] "); crate::console::puts(m); crate::console::puts("=0x");
    unsafe { crate::put_hex(v) }; crate::console::puts("\n");
}
fn ticks() -> u64 { unsafe { read_volatile(&raw const crate::arch::TICKS) } }

fn find() -> Option<(u32, u32, u32)> {
    let mut bus = 0u32;
    while bus < 16 {
        let mut dev = 0u32;
        while dev < 32 {
            let id = pr(bus, dev, 0);
            if id & 0xFFFF != 0xFFFF {
                let cls = pr(bus, dev, 0x08);
                if (cls >> 24) & 0xFF == 0x0C && (cls >> 16) & 0xFF == 0x03 && (cls >> 8) & 0xFF == 0x30 {
                    let lo = pr(bus, dev, 0x10);
                    if lo & 6 == 4 {
                        let hi = pr(bus, dev, 0x14);
                        if hi != 0 { log("BAR above 4GiB, skipped"); return None; }
                    }
                    let base = lo & !0xF;
                    if base != 0 { return Some((base, bus, dev)); }
                }
            }
            dev += 1;
        }
        bus += 1;
    }
    None
}

unsafe fn ring_push(ring: *mut Trb, cap: usize, idx: &mut usize, cyc: &mut bool, mut trb: Trb) -> u32 {
    if *idx >= cap - 1 {
        *idx = 0;
        *cyc = !*cyc;
    }
    trb.0[3] = (trb.0[3] & !1) | (*cyc as u32);
    let addr = ring.add(*idx) as u32;
    write_volatile(ring.add(*idx), trb);
    *idx += 1;
    if *idx >= cap - 1 {
        // xHCI 环形队列要求末项为 Link TRB（Type=6、TC=1、指向环首）；
        // 写入当前周期的 Link 后再回绕并翻转生产周期，避免控制器顺序越界读取。
        let base = ring as u32;
        let link = Trb([base, 0, 0, (6 << 10) | (1 << 1) | (*cyc as u32)]);
        write_volatile(ring.add(cap - 1), link);
        fence(Ordering::SeqCst);
        *idx = 0;
        *cyc = !*cyc;
        crate::console::puts("[xhci] ring wrap\n");
    }
    addr
}

unsafe fn next_event() -> Option<Trb> {
    let ev = &mut *(&raw mut EVT_RING);
    let trb = ev.0[EVT_IDX];
    if (trb.0[3] & 1) != (EVT_CYC as u32) {
        return None;
    }
    EVT_IDX += 1;
    if EVT_IDX >= 64 {
        EVT_IDX = 0;
        EVT_CYC = !EVT_CYC;
        crate::console::puts("[xhci] evt wrap\n");
    }
    let erdp = (addr_of!(EVT_RING) as u32 + (EVT_IDX as u32) * 16) | 8;
    wr64(RT + RT_IR0 + IR_ERDP, erdp as u64);
    fence(Ordering::SeqCst);
    Some(trb)
}

unsafe fn wait_evt_type(typ: u32, slot: u8, timeout_ms: u64) -> Option<Trb> {
    let t0 = ticks();
    loop {
        if let Some(ev) = next_event() {
            let et = (ev.0[3] >> 10) & 0x3F;
            let cc = (ev.0[2] >> 24) & 0xFF;
            if et == typ {
                if cc == 1 {
                    if slot == 0 || ((ev.0[3] >> 24) & 0xFF) as u8 == slot {
                        return Some(ev);
                    }
                } else if et == 33 {
                    loghex("command completion error", cc as u64);
                    loghex("command control", ev.0[3] as u64);
                    return None;
                }
            }
        }
        if ticks().wrapping_sub(t0) > timeout_ms / 10 {
            return None;
        }
    }
}

unsafe fn cmd(param: u64, typ: u32, slot: u8) -> Option<Trb> {
    let trb = Trb([param as u32, (param >> 32) as u32, 0,
                   (typ << 10) | ((slot as u32) << 24)]);
    let addr = ring_push(addr_of_mut!(CMD_RING.0) as *mut Trb, 64, &mut CMD_IDX, &mut CMD_CYC, trb);
    fence(Ordering::SeqCst);
    wr32(DB, 0);
    let ev = wait_evt_type(33, 0, 300)?;
    let _ = addr;
    Some(ev)
}

unsafe fn ctrl(di: usize, bm: u8, req: u8, val: u16, idx: u16, data: *mut u8, len: usize, dir_in: bool) -> Option<usize> {
    let d = &mut DEVS[di];
    if !d.active { return None; }
    let slot = d.slot;
    let maxp = d.maxp0 as usize;
    if maxp == 0 { return None; }
    let setup = [bm, req, val as u8, (val >> 8) as u8, idx as u8, (idx >> 8) as u8, len as u8, (len >> 8) as u8];
    let setup_word = u64::from_le_bytes([setup[0], setup[1], setup[2], setup[3], setup[4], setup[5], setup[6], setup[7]]);
    let trt = if len == 0 { 0u32 } else if dir_in { 3u32 } else { 2u32 };
    let ring = addr_of_mut!(CTRL_RINGS[di].0) as *mut Trb;
    let setup_trb = Trb([setup_word as u32, (setup_word >> 32) as u32, 8,
                         (2 << 10) | (1 << 6) | (trt << 16)]);
    ring_push(ring, 64, &mut d.ctrl_idx, &mut d.ctrl_cyc, setup_trb);
    if len > 0 {
        let dtrb = Trb([data as u32, (data as u64 >> 32) as u32, len as u32,
                        (3 << 10) | (if dir_in { 1 << 16 } else { 0 })]);
        ring_push(ring, 64, &mut d.ctrl_idx, &mut d.ctrl_cyc, dtrb);
    }
    let st_dir = if len == 0 { 1u32 } else if dir_in { 0u32 } else { 1u32 };
    let strb = Trb([0, 0, 0, (4 << 10) | (1 << 5) | (st_dir << 16)]);
    ring_push(ring, 64, &mut d.ctrl_idx, &mut d.ctrl_cyc, strb);
    fence(Ordering::SeqCst);
    wr32(DB + (slot as u32) * 4, 1);
    let ev = wait_evt_type(32, slot, 500)?;
    let cc = (ev.0[2] >> 24) & 0xFF;
    if cc != 1 {
        loghex("ctrl event cc", cc as u64);
        return None;
    }
    let ep = (ev.0[3] >> 16) & 0x1F;
    if ep != 1 {
        loghex("ctrl event ep", ep as u64);
        return None;
    }
    let rem = ev.0[2] & 0x00FF_FFFF;
    let actual = if len == 0 { 0 } else if (rem as usize) <= len { len - rem as usize } else { len };
    Some(actual)
}

unsafe fn ctrl_in_into(di: usize, bm: u8, req: u8, val: u16, idx: u16, buf: *mut u8, len: usize) -> Option<usize> {
    let mut i = 0usize;
    while i < len { write_volatile(buf.add(i), 0); i += 1; }
    ctrl(di, bm, req, val, idx, buf, len, true)
}

unsafe fn ctrl_nodata(di: usize, bm: u8, req: u8, val: u16, idx: u16) -> bool {
    let din = bm & 0x80 != 0;
    ctrl(di, bm, req, val, idx, core::ptr::null_mut(), 0, din).is_some()
}

fn endpoint_type_in(proto: u8) -> u32 { 7 }

unsafe fn arm_irq(di: usize) {
    let d = &mut DEVS[di];
    if !d.active { return; }
    let buf = &mut HID_BUF[di];
    let maxp = d.ep_maxp as usize;
    if maxp == 0 { return; }
    let trb = Trb([addr_of_mut!(HID_BUF[di]) as u32 + 0, 0, maxp as u32, (1 << 10) | (1 << 5)]);
    let ptr = ring_push(addr_of_mut!(EP_RINGS[di].0) as *mut Trb, 128, &mut d.ep_idx, &mut d.ep_cyc, trb);
    d.armed = true;
    let _ = ptr;
    fence(Ordering::SeqCst);
    wr32(DB + (d.slot as u32) * 4, 3);
}

unsafe fn handle_event(ev: Trb) {
    let et = (ev.0[3] >> 10) & 0x3F;
    if et != 32 { return; }
    let cc = (ev.0[2] >> 24) & 0xFF;
    let slot = ((ev.0[3] >> 24) & 0xFF) as u8;
    let ep = (ev.0[3] >> 16) & 0x1F;
    if ep != 3 { return; }
    let mut di = usize::MAX;
    let mut i = 0usize;
    while i < ND {
        if DEVS[i].active && DEVS[i].slot == slot { di = i; break; }
        i += 1;
    }
    if di == usize::MAX { return; }
    if cc == 1 {
        let rem = (ev.0[2] & 0x00FF_FFFF) as usize;
        let maxp = DEVS[di].ep_maxp as usize;
        let n = if rem <= maxp { maxp - rem } else { maxp };
        let b = core::slice::from_raw_parts(addr_of!(HID_BUF[di]) as *const u8, n.max(3).min(8));
        if DEVS[di].proto == 1 {
            crate::uhci::feed_kbd_report(b);
        } else if DEVS[di].proto == 2 {
            crate::uhci::feed_mouse_report(b, maxp as u8);
        }
    } else if cc != 13 {
        loghex("irq event cc", cc as u64);
    }
    DEVS[di].armed = false;
    arm_irq(di);
}

pub fn poll() {
    unsafe {
        if !READY { return; }
        let mut n = 0;
        while n < 16 {
            match next_event() {
                Some(ev) => { handle_event(ev); n += 1; }
                None => break,
            }
        }
    }
}

pub fn present() -> (bool, bool) { unsafe { (KBD_ON, MOUSE_ON) } }
pub fn mouse_present() -> bool { unsafe { MOUSE_ON } }

unsafe fn parse_hid(n: usize) -> Option<(u8, u8, u8, u8, u8)> {
    let b = core::slice::from_raw_parts(addr_of!(XBUF) as *const u8, n);
    if n < 9 || b[1] != 2 { return None; }
    let mut off = 9usize;
    let mut iface = 0u8;
    let mut proto = 0u8;
    let mut is_hid = false;
    while off + 2 <= n {
        let l = b[off] as usize;
        let t = b[off + 1];
        if l < 2 || off + l > n { break; }
        if t == 4 && l >= 9 {
            iface = b[off + 2];
            is_hid = b[off + 5] == 3 && b[off + 6] == 1;
            proto = b[off + 7];
        } else if t == 5 && l >= 7 && is_hid && (b[off + 2] & 0x80) != 0 && (b[off + 3] & 3) == 3 {
            let ep = b[off + 2] & 0x0F;
            let maxp = b[off + 4] as u16 | ((b[off + 5] as u16) << 8);
            let interval = b[off + 6];
            return Some((iface, proto, ep, maxp.min(64) as u8, interval));
        }
        off += l;
    }
    None
}

unsafe fn setup_device(port: u8, speed: u8) -> bool {
    if ND >= 2 { return false; }
    let ev = match cmd(0, 9, 0) { Some(e) => e, None => { log("enable slot timeout"); return false; } };
    let slot = ((ev.0[3] >> 24) & 0xFF) as u8;
    if slot == 0 || slot >= 32 { loghex("bad slot", slot as u64); return false; }
    let di = ND;
    ND += 1;
    let dc_ptr = addr_of_mut!(DEV_CTX[di].0) as *const u32 as u64;
    DCBAA.0[slot as usize] = dc_ptr;
    for i in 0..256 { DEV_CTX[di].0[i] = 0; }
    for i in 0..256 { INPUT_CTX.0[i] = 0; }
    let cw = if CSZ { 16usize } else { 8usize };
    let slot_off = cw;
    let ep_off = cw * 2;
    let maxp0: u32 = if speed == 3 { 64 } else { 8 };
    INPUT_CTX.0[0] = 0;
    INPUT_CTX.0[1] = 1 | (1 << 1);
    INPUT_CTX.0[slot_off] = ((speed as u32) << 20) | (1 << 27);
    INPUT_CTX.0[slot_off + 1] = (port as u32) << 16;
    INPUT_CTX.0[ep_off + 1] = (4 << 3) | (maxp0 << 16);
    let ring0 = addr_of_mut!(CTRL_RINGS[di].0) as u32;
    INPUT_CTX.0[ep_off + 2] = (ring0 & !0xF) | 1;
    INPUT_CTX.0[ep_off + 3] = 0;
    INPUT_CTX.0[ep_off + 4] = 8;
    let inp = addr_of_mut!(INPUT_CTX.0) as *const u32 as u64;
    if cmd(inp, 11, slot).is_none() { log("address device failed"); return false; }
    let mut d = DEVS[di];
    d.slot = slot; d.port = port; d.speed = speed; d.maxp0 = maxp0 as u8;
    d.ctrl_idx = 0; d.ctrl_cyc = true;
    d.active = true;
    DEVS[di] = d;
    let n = match ctrl_in_into(di, 0x80, 6, 0x0100, 0, addr_of_mut!(XBUF) as *mut u8, 18) {
        Some(x) => x, None => { log("get device desc failed"); return false; }
    };
    let bm0 = if n >= 8 { XBUF[7] } else { 8 };
    if bm0 != 0 {
        DEVS[di].maxp0 = bm0;
        loghex("device maxp0", bm0 as u64);
    }
    let mut x = match ctrl_in_into(di, 0x80, 6, 0x0200, 0, addr_of_mut!(XBUF) as *mut u8, 9) {
        Some(x) => x, None => { log("get cfg9 failed"); return false; }
    };
    if x < 9 { log("cfg9 short"); return false; }
    let total = (XBUF[2] as usize) | ((XBUF[3] as usize) << 8);
    let total = total.min(200);
    x = match ctrl_in_into(di, 0x80, 6, 0x0200, 0, addr_of_mut!(XBUF) as *mut u8, total) {
        Some(x) => x, None => { log("get cfg failed"); return false; }
    };
    let (iface, proto, ep, maxp, interval) = match parse_hid(x) {
        Some(v) => v, None => { log("no hid iface"); return false; }
    };
    DEVS[di].proto = proto;
    if !ctrl_nodata(di, 0x00, 9, 1, 0) { log("set cfg failed"); return false; }
    let _ = ctrl_nodata(di, 0x21, 0x0B, 1, iface as u16);
    let _ = ctrl_nodata(di, 0x21, 0x0A, 0, iface as u16);
    // Configure Endpoint: add slot + EP IN (DCI 3)
    let dci: u32 = 3;
    for i in 0..256 { INPUT_CTX.0[i] = 0; }
    INPUT_CTX.0[1] = 1 | (1 << dci);
    let so = cw;
    let eo = cw * (1 + dci as usize);
    INPUT_CTX.0[so] = ((speed as u32) << 20) | (3 << 27);
    INPUT_CTX.0[so + 1] = (port as u32) << 16;
    INPUT_CTX.0[eo] = ((interval as u32) << 16);
    INPUT_CTX.0[eo + 1] = (3 << 1) | (endpoint_type_in(proto) << 3) | ((maxp as u32) << 16);
    let er = addr_of_mut!(EP_RINGS[di].0) as u32;
    INPUT_CTX.0[eo + 2] = (er & !0xF) | 1;
    INPUT_CTX.0[eo + 3] = 0;
    INPUT_CTX.0[eo + 4] = maxp as u32;
    let inp2 = addr_of_mut!(INPUT_CTX.0) as *const u32 as u64;
    if cmd(inp2, 12, slot).is_none() { log("configure endpoint failed"); return false; }
    let d2 = &mut DEVS[di];
    d2.ep_idx = 0; d2.ep_cyc = true; d2.ep_maxp = maxp; d2.armed = false;
    arm_irq(di);
    if proto == 1 { KBD_ON = true; } else if proto == 2 { MOUSE_ON = true; }
    crate::console::puts("[xhci] device slot=");
    unsafe { crate::put_hex(slot as u64) };
    crate::console::puts(" port=");
    unsafe { crate::put_hex(port as u64) };
    crate::console::puts(" proto=");
    unsafe { crate::put_hex(proto as u64) };
    crate::console::puts(" ep=");
    unsafe { crate::put_hex(ep as u64) };
    crate::console::puts(" maxp=");
    unsafe { crate::put_hex(maxp as u64) };
    crate::console::puts("\n");
    true
}

pub fn init() {
    unsafe {
        if READY { return; }
        let (base, bus, dev) = match find() {
            Some(x) => x, None => return,
        };
        let cmdreg = pr(bus, dev, 0x04);
        pw(bus, dev, 0x04, cmdreg | 0x6);
        MMIO = base;
        let caplen = (rd32(base + CAP) & 0xFF) as u32;
        OP = base + caplen;
        let rtsoff = rd32(base + 0x18);
        let dboff = rd32(base + 0x14);
        RT = base + rtsoff;
        DB = base + dboff;
        let hcs1 = rd32(base + 0x04);
        let hcc1 = rd32(base + 0x10);
        MAX_PORTS = (hcs1 >> 24) & 0xFF;
        let max_slots = (hcs1 & 0xFF).min(32);
        CSZ = (hcc1 & (1 << 2)) != 0;
        log("controller found");
        loghex("caplen", caplen as u64);
        loghex("maxports", MAX_PORTS as u64);
        loghex("maxslots", max_slots as u64);
        loghex("csz", CSZ as u64);
        // reset
        wr32(OP + OP_USBCMD, 0);
        delay_ms(10);
        wr32(OP + OP_USBCMD, 2);
        let t0 = ticks();
        while rd32(OP + OP_USBCMD) & 2 != 0 && ticks().wrapping_sub(t0) < 50 { }
        delay_ms(10);
        let t1 = ticks();
        while rd32(OP + OP_USBSTS) & (1 << 11) != 0 && ticks().wrapping_sub(t1) < 100 { }
        // rings
        for i in 0..32 { DCBAA.0[i] = 0; }
        for i in 0..64 { EVT_RING.0[i] = ZT; CMD_RING.0[i] = ZT; }
        ERST.0[0] = addr_of!(EVT_RING.0) as u32;
        ERST.0[1] = 0;
        ERST.0[2] = 64;
        ERST.0[3] = 0;
        EVT_IDX = 0; EVT_CYC = true;
        CMD_IDX = 0; CMD_CYC = true;
        wr64(OP + OP_DCBAAP, addr_of!(DCBAA.0) as *const u64 as u64);
        wr32(OP + OP_CONFIG, max_slots);
        wr32(RT + RT_IR0 + IR_IMOD, 0);
        wr32(RT + RT_IR0 + IR_IMAN, 0);
        wr32(RT + RT_IR0 + IR_ERSTSZ, 1);
        wr64(RT + RT_IR0 + IR_ERSTBA, addr_of!(ERST.0) as *const u32 as u64);
        wr64(RT + RT_IR0 + IR_ERDP, addr_of!(EVT_RING.0) as *const Trb as u64);
        wr64(OP + OP_CRCR, addr_of!(CMD_RING.0) as *const Trb as u64 | 1);
        wr32(OP + OP_USBCMD, 1);
        delay_ms(20);
        READY = true;
        // scan ports
        let mut p = 1u32;
        while p <= MAX_PORTS {
            let reg = OP + 0x400 + (p - 1) * 0x10;
            let mut v = rd32(reg);
            if v & (1 << 9) == 0 {
                wr32(reg, v | (1 << 9));
                delay_ms(20);
                v = rd32(reg);
            }
            if v & 1 != 0 {
                loghex("port seen", (p as u64) << 32 | v as u64);
                // clear change bits then reset
                wr32(reg, v | (1 << 17) | (1 << 18) | (1 << 20) | (1 << 21) | (1 << 22) | (1 << 23));
                delay_ms(10);
                v = rd32(reg);
                wr32(reg, (v & !(0xF << 5)) | (1 << 4));
                let t = ticks();
                loop {
                    v = rd32(reg);
                    if v & (1 << 21) != 0 || ticks().wrapping_sub(t) > 100 { break; }
                }
                wr32(reg, v | (1 << 21) | (1 << 17) | (1 << 18) | (1 << 20) | (1 << 22) | (1 << 23));
                delay_ms(15);
                v = rd32(reg);
                let speed = ((v >> 10) & 0xF) as u8;
                loghex("port reset", (p as u64) << 40 | (speed as u64) << 32 | v as u64);
                if v & 1 != 0 && speed != 0 {
                    if setup_device(p as u8, speed) {
                        if KBD_ON && MOUSE_ON { break; }
                    }
                }
            }
            p += 1;
        }
        if ND > 0 {
            ring_pressure();
        }
        log("init done");
    }
}

/// 命令环/控制环回绕压测：各入队 70 笔（> 环容量 64），确认 Link TRB/周期翻转后仍成功。
unsafe fn ring_pressure() {
    let mut cok = 0usize;
    let mut cfail = 0usize;
    let mut i = 0usize;
    while i < 70 {
        match ctrl_in_into(0, 0x80, 6, 0x0100, 0, addr_of_mut!(XBUF) as *mut u8, 18) {
            Some(18) => cok += 1,
            _ => cfail += 1,
        }
        i += 1;
    }
    crate::console::puts("[xhci] ctrl wrap ok=");
    crate::put_num(cok as u64);
    crate::console::puts(" fail=");
    crate::put_num(cfail as u64);
    crate::console::puts("\n");
    let mut mok = 0usize;
    let mut mfail = 0usize;
    i = 0;
    while i < 70 {
        if cmd(0, 23, 0).is_some() {
            mok += 1;
        } else {
            mfail += 1;
        }
        i += 1;
    }
    crate::console::puts("[xhci] cmd wrap ok=");
    crate::put_num(mok as u64);
    crate::console::puts(" fail=");
    crate::put_num(mfail as u64);
    crate::console::puts("\n");
}
