// wfOS x64 · 配置盘（实验性小容量持久化）
// 版权 (c) 2026 WenFan_wfcc。
// 在 LBA 0 写一个带魔数/版本/校验的配置扇区；只认空白小盘或已带 WFCFG 魔数的盘，
// 不会主动改写任意有数据的大硬盘。正式版应迁到 WFS/可写文件系统。
use crate::ata::{self, Disk};

const MAGIC: &[u8; 8] = b"WFCFG001";
const OFF_VER: usize = 8;
const OFF_SPEED: usize = 12;
const OFF_NAT: usize = 16;
const OFF_LINES: usize = 20;
const OFF_RIPPLE: usize = 24;
const OFF_SUM: usize = 28;

static mut DISK: Option<Disk> = None;

pub fn available() -> bool {
    unsafe { (&*(&raw const DISK)).is_some() }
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
fn sum(b: &[u8; 512]) -> u32 {
    let mut s = 0x811c9dc5u32;
    let mut i = 0;
    while i < OFF_SUM {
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
            if rd32(&buf, OFF_VER) != 1 || rd32(&buf, OFF_SUM) != sum(&buf) {
                crate::desktop::slog("[cfg] bad checksum/version, ignored\n");
                return;
            }
            let speed = rd32(&buf, OFF_SPEED) as usize;
            let natural = rd32(&buf, OFF_NAT) != 0;
            let lines = rd32(&buf, OFF_LINES) as usize;
            let ripple = rd32(&buf, OFF_RIPPLE) != 0;
            crate::mouse::set_state(speed, natural, lines, ripple);
            DISK = Some(d);
            crate::desktop::slog("[cfg] loaded speed=");
            crate::desktop::slog(crate::mouse::speed_label());
            crate::desktop::slog(" natural=");
            crate::desktop::slogu(natural as u64);
            crate::desktop::slog(" lines=");
            crate::desktop::slogu(lines as u64);
            crate::desktop::slog(" ripple=");
            crate::desktop::slogu(ripple as u64);
            crate::desktop::slog("\n");
        } else if blank(&buf) && d.sectors > 0 && d.sectors <= 4096 {
            // 空白小盘：作为配置盘，首次保存时写入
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
        wr32(&mut buf, OFF_VER, 1);
        wr32(&mut buf, OFF_SPEED, crate::mouse::speed_idx() as u32);
        wr32(&mut buf, OFF_NAT, crate::mouse::natural() as u32);
        wr32(&mut buf, OFF_LINES, crate::mouse::lines() as u32);
        wr32(&mut buf, OFF_RIPPLE, crate::mouse::ripple_enabled() as u32);
        let s = sum(&buf);
        wr32(&mut buf, OFF_SUM, s);
        if ata::write(d, 0, &buf) {
            crate::desktop::slog("[cfg] saved speed=");
            crate::desktop::slog(crate::mouse::speed_label());
            crate::desktop::slog(" natural=");
            crate::desktop::slogu(crate::mouse::natural() as u64);
            crate::desktop::slog(" lines=");
            crate::desktop::slogu(crate::mouse::lines() as u64);
            crate::desktop::slog(" ripple=");
            crate::desktop::slogu(crate::mouse::ripple_enabled() as u64);
            crate::desktop::slog("\n");
        } else {
            crate::desktop::slog("[cfg] save failed\n");
        }
    }
}
