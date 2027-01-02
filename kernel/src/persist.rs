// wfOS x64 · 配置盘（实验性小容量持久化）
// 版权 (c) 2026 WenFan_wfcc。
// LBA 0：WFCFG001 配置扇区。v1 仅鼠标四项；v2 追加首次设置/壁纸/任务栏名称/苹果模式/用户名。
// 只认带 WFCFG 魔数的盘，或全零小盘（≤4096 扇区）；不会改写任意有数据的大硬盘。
use crate::ata::{self, Disk};

const MAGIC: &[u8; 8] = b"WFCFG001";
const OFF_VER: usize = 8;
const OFF_SPEED: usize = 12;
const OFF_NAT: usize = 16;
const OFF_LINES: usize = 20;
const OFF_RIPPLE: usize = 24;
const OFF_SUM: usize = 28;
const OFF_SETUP: usize = 32;
const OFF_WP: usize = 36;
const OFF_NAMES: usize = 40;
const OFF_MAC: usize = 44;
const OFF_UNAME: usize = 48;
const OFF_ULEN: usize = 72;
const OFF_SUM2: usize = 76;
const OFF_WFAN: usize = 80;
const OFF_WFA: usize = 84;
const WFA_ENTRY: usize = 76;
const MAX_WFA: usize = 5;
const OFF_SUM3: usize = 464;

static mut DISK: Option<Disk> = None;
static mut SETUP: bool = false;

pub fn available() -> bool {
    unsafe { (&*(&raw const DISK)).is_some() }
}

pub fn skip_setup() -> bool {
    unsafe { SETUP }
}

fn rd32(b: &[u8; 512], o: usize) -> u32 {
    (b[o] as u32) | ((b[o + 1] as u32) << 8) | ((b[o + 2] as u32) << 16) | ((b[o + 3] as u32) << 24)
}
fn wr32(b: &mut [u8; 512], o: usize, v: u32) {
    b[o] = v as u8;
    b[o + 1] = (v >> 8) as u8;
    b[o + 2] = (v >> 16) as u8;
    b[o + 3] = (v >> 24) as u8;
}
fn sum_n(b: &[u8; 512], n: usize) -> u32 {
    let mut s = 0x811c9dc5u32;
    let mut i = 0;
    while i < n && i < b.len() {
        s ^= b[i] as u32;
        s = s.wrapping_mul(0x0100_0193);
        i += 1;
    }
    s
}
fn blank(b: &[u8; 512]) -> bool {
    let mut i = 0;
    while i < b.len() {
        if b[i] != 0 {
            return false;
        }
        i += 1;
    }
    true
}

fn load_mouse(buf: &[u8; 512]) {
    let speed = rd32(buf, OFF_SPEED) as usize;
    let natural = rd32(buf, OFF_NAT) != 0;
    let lines = rd32(buf, OFF_LINES) as usize;
    let ripple = rd32(buf, OFF_RIPPLE) != 0;
    crate::mouse::set_state(speed, natural, lines, ripple);
    crate::desktop::slog("[cfg] mouse speed=");
    crate::desktop::slog(crate::mouse::speed_label());
    crate::desktop::slog(" natural=");
    crate::desktop::slogu(natural as u64);
    crate::desktop::slog(" lines=");
    crate::desktop::slogu(lines as u64);
    crate::desktop::slog(" ripple=");
    crate::desktop::slogu(ripple as u64);
    crate::desktop::slog("\n");
}

pub fn load() {
    unsafe {
        let d = match ata::probe(true) {
            Some(d) => d,
            None => return,
        };
        let mut buf = [0u8; 512];
        if !ata::read(&d, 0, &mut buf) {
            return;
        }
        if &buf[0..8] == MAGIC {
            let ver = rd32(&buf, OFF_VER);
            if ver == 1 && rd32(&buf, OFF_SUM) == sum_n(&buf, OFF_SUM) {
                load_mouse(&buf);
                DISK = Some(d);
                crate::desktop::slog("[cfg] v1 loaded (mouse only)\n");
                return;
            }
            if ver == 2 && rd32(&buf, OFF_SUM2) == sum_n(&buf, OFF_SUM2) {
                load_mouse(&buf);
                SETUP = rd32(&buf, OFF_SETUP) != 0;
                crate::desktop::persist_set_wp(rd32(&buf, OFF_WP) as u8);
                crate::desktop::persist_set_names(rd32(&buf, OFF_NAMES) != 0);
                crate::desktop::persist_set_mac(rd32(&buf, OFF_MAC) != 0);
                let ul = (rd32(&buf, OFF_ULEN) as usize).min(24);
                let mut s = [0u8; 24];
                let mut i = 0;
                while i < ul {
                    s[i] = buf[OFF_UNAME + i];
                    i += 1;
                }
                if let Ok(nm) = core::str::from_utf8(&s[..ul]) {
                    crate::desktop::persist_set_user(nm);
                }
                DISK = Some(d);
                crate::desktop::slog("[cfg] v2 loaded setup=");
                crate::desktop::slogu(SETUP as u64);
                crate::desktop::slog(" wp=");
                crate::desktop::slogu(rd32(&buf, OFF_WP) as u64);
                crate::desktop::slog(" names=");
                crate::desktop::slogu(rd32(&buf, OFF_NAMES) as u64);
                crate::desktop::slog(" mac=");
                crate::desktop::slogu(rd32(&buf, OFF_MAC) as u64);
                crate::desktop::slog(" user=");
                crate::desktop::slog(crate::desktop::uname_str());
                crate::desktop::slog("\n");
                return;
            }
            if ver == 3 && rd32(&buf, OFF_SUM3) == sum_n(&buf, OFF_SUM3) {
                load_mouse(&buf);
                SETUP = rd32(&buf, OFF_SETUP) != 0;
                crate::desktop::persist_set_wp(rd32(&buf, OFF_WP) as u8);
                crate::desktop::persist_set_names(rd32(&buf, OFF_NAMES) != 0);
                crate::desktop::persist_set_mac(rd32(&buf, OFF_MAC) != 0);
                let ul = (rd32(&buf, OFF_ULEN) as usize).min(24);
                let mut s = [0u8; 24];
                let mut i = 0;
                while i < ul { s[i] = buf[OFF_UNAME + i]; i += 1; }
                if let Ok(nm) = core::str::from_utf8(&s[..ul]) { crate::desktop::persist_set_user(nm); }
                let n = (rd32(&buf, OFF_WFAN) as usize).min(MAX_WFA);
                let mut wi = 0usize;
                while wi < n {
                    let o = OFF_WFA + wi * WFA_ENTRY;
                    let idn = (buf[o + 28] as usize).min(28);
                    let vern = (buf[o + 45] as usize).min(16);
                    let namen = (buf[o + 74] as usize).min(28);
                    let id = &buf[o..o + idn];
                    let vv = &buf[o + 29..o + 29 + vern];
                    let nnn = &buf[o + 46..o + 46 + namen];
                    crate::wfa::restore_reg(nnn, vv, id);
                    wi += 1;
                }
                DISK = Some(d);
                crate::desktop::slog("[cfg] v3 loaded setup=");
                crate::desktop::slogu(SETUP as u64);
                crate::desktop::slog(" wp=");
                crate::desktop::slogu(rd32(&buf, OFF_WP) as u64);
                crate::desktop::slog(" names=");
                crate::desktop::slogu(rd32(&buf, OFF_NAMES) as u64);
                crate::desktop::slog(" mac=");
                crate::desktop::slogu(rd32(&buf, OFF_MAC) as u64);
                crate::desktop::slog(" wfa=");
                crate::desktop::slogu(n as u64);
                crate::desktop::slog(" user=");
                crate::desktop::slog(crate::desktop::uname_str());
                crate::desktop::slog("\n");
                return;
            }
            crate::desktop::slog("[cfg] bad checksum/version, ignored\n");
        } else if blank(&buf) && d.sectors > 0 && d.sectors <= 4096 {
            DISK = Some(d);
            crate::desktop::slog("[cfg] blank config disk ready\n");
        }
    }
}

pub fn save() {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(d) => d,
            None => return,
        };
        let mut buf = [0u8; 512];
        buf[0..8].copy_from_slice(MAGIC);
        wr32(&mut buf, OFF_VER, 3);
        wr32(&mut buf, OFF_SPEED, crate::mouse::speed_idx() as u32);
        wr32(&mut buf, OFF_NAT, crate::mouse::natural() as u32);
        wr32(&mut buf, OFF_LINES, crate::mouse::lines() as u32);
        wr32(&mut buf, OFF_RIPPLE, crate::mouse::ripple_enabled() as u32);
        wr32(&mut buf, OFF_SETUP, crate::desktop::persist_setup_done() as u32);
        wr32(&mut buf, OFF_WP, crate::desktop::persist_wp() as u32);
        wr32(&mut buf, OFF_NAMES, crate::desktop::persist_names() as u32);
        wr32(&mut buf, OFF_MAC, crate::desktop::persist_mac() as u32);
        let nm = crate::desktop::uname_str().as_bytes();
        let ul = nm.len().min(24);
        buf[OFF_UNAME..OFF_UNAME + ul].copy_from_slice(&nm[..ul]);
        wr32(&mut buf, OFF_ULEN, ul as u32);
        let s = sum_n(&buf, OFF_SUM2);
        wr32(&mut buf, OFF_SUM2, s);
        // v3: 追加 WFA 已安装登记（最多 5 条；id/版本/名称）
        let wn = crate::wfa::count().min(MAX_WFA);
        wr32(&mut buf, OFF_WFAN, wn as u32);
        let mut wi = 0usize;
        while wi < wn {
            let o = OFF_WFA + wi * WFA_ENTRY;
            let id = crate::wfa::reg_id(wi);
            let vv = crate::wfa::reg_ver(wi);
            let nm = crate::wfa::reg_name(wi);
            let il = id.len().min(28);
            let vl = vv.len().min(16);
            let nl = nm.len().min(28);
            buf[o..o + il].copy_from_slice(&id[..il]);
            buf[o + 28] = il as u8;
            buf[o + 29..o + 29 + vl].copy_from_slice(&vv[..vl]);
            buf[o + 45] = vl as u8;
            buf[o + 46..o + 46 + nl].copy_from_slice(&nm[..nl]);
            buf[o + 74] = nl as u8;
            wi += 1;
        }
        let s3 = sum_n(&buf, OFF_SUM3);
        wr32(&mut buf, OFF_SUM3, s3);
        if ata::write(d, 0, &buf) {
            crate::desktop::slog("[cfg] saved setup=");
            crate::desktop::slogu(crate::desktop::persist_setup_done() as u64);
            crate::desktop::slog(" wp=");
            crate::desktop::slogu(crate::desktop::persist_wp() as u64);
            crate::desktop::slog(" names=");
            crate::desktop::slogu(crate::desktop::persist_names() as u64);
            crate::desktop::slog(" mac=");
            crate::desktop::slogu(crate::desktop::persist_mac() as u64);
            crate::desktop::slog(" user=");
            crate::desktop::slog(crate::desktop::uname_str());
            crate::desktop::slog(" wfa=");
            crate::desktop::slogu(wn as u64);
            crate::desktop::slog("\n");
        } else {
            crate::desktop::slog("[cfg] save failed\n");
        }
    }
}
