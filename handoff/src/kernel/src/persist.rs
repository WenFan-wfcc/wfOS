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
const CFG_LBA_BACKUP: u64 = 3;

// 记事本独立存储扇区（配置盘 LBA1 主副本 + LBA2 备份副本；避开 LBA0 配置扇区与 LBA16 起 WFA 区）
const NOTE_LBA: u64 = 1;
const NOTE_LBA_BACKUP: u64 = 2;
const NOTE_MAGIC: &[u8; 8] = b"WFNOTE01";
const NOTE_CAP: usize = 480;
const NOTE_OFF_LEN: usize = 8;
const NOTE_OFF_SUM: usize = 12;
const NOTE_OFF_DATA: usize = 16;

fn note_sum(b: &[u8]) -> u32 {
    let mut s = 0x811c9dc5u32;
    let mut i = 0usize;
    while i < b.len() {
        s ^= b[i] as u32;
        s = s.wrapping_mul(0x0100_0193);
        i += 1;
    }
    s
}

/// 读取记事本：优先 LBA1 主副本，损坏/缺失时回退 LBA2 备份；返回 (长度, 副本号 1/2)。
pub fn note_read(out: &mut [u8]) -> Option<(usize, u8)> {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(d) => d,
            None => return None,
        };
        if d.sectors < NOTE_LBA_BACKUP + 1 {
            return None;
        }
        let cap = out.len().min(NOTE_CAP);
        let mut idx = 0usize;
        while idx < 2 {
            let lba = if idx == 0 { NOTE_LBA } else { NOTE_LBA_BACKUP };
            let mut buf = [0u8; 512];
            if ata::read(d, lba, &mut buf) && &buf[0..8] == NOTE_MAGIC {
                let len = rd32(&buf, NOTE_OFF_LEN) as usize;
                if len <= cap && rd32(&buf, NOTE_OFF_SUM) == note_sum(&buf[NOTE_OFF_DATA..NOTE_OFF_DATA + len]) {
                    out[..len].copy_from_slice(&buf[NOTE_OFF_DATA..NOTE_OFF_DATA + len]);
                    return Some((len, if idx == 0 { 1 } else { 2 }));
                }
                crate::desktop::slog("[note] copy checksum bad, try fallback
");
            }
            idx += 1;
        }
        None
    }
}

/// 写入记事本：先写备份 LBA2，再写主 LBA1，并逐扇区回读校验（双副本原子风格）。
pub fn note_write(data: &[u8]) -> bool {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(d) => d,
            None => {
                crate::desktop::slog("[note] save failed: no config disk
");
                return false;
            }
        };
        if d.sectors < NOTE_LBA_BACKUP + 1 || data.len() > NOTE_CAP {
            crate::desktop::slog("[note] save failed: disk too small or note too long
");
            return false;
        }
        let mut buf = [0u8; 512];
        buf[0..8].copy_from_slice(NOTE_MAGIC);
        wr32(&mut buf, NOTE_OFF_LEN, data.len() as u32);
        wr32(&mut buf, NOTE_OFF_SUM, note_sum(data));
        buf[NOTE_OFF_DATA..NOTE_OFF_DATA + data.len()].copy_from_slice(data);
        let mut ok = true;
        let mut i = 0usize;
        while i < 2 {
            let lba = if i == 0 { NOTE_LBA_BACKUP } else { NOTE_LBA };
            if !ata::write(d, lba, &buf) {
                ok = false;
            } else {
                let mut rb = [0u8; 512];
                if !ata::read(d, lba, &mut rb) || rb != buf {
                    ok = false;
                }
            }
            i += 1;
        }
        crate::desktop::slog("[note] saved len=");
        crate::desktop::slogu(data.len() as u64);
        crate::desktop::slog(" dual=");
        crate::desktop::slogu(ok as u64);
        crate::desktop::slog("
");
        ok
    }
}

// HDA 音量/静音持久化（配置盘 LBA4 主副本 + LBA5 备份副本；避开 LBA0/3 配置、LBA1/2 记事本、LBA4..15 空闲、LBA16 起 WFA）
const AUDIO_MAGIC: &[u8; 8] = b"WFAUD001";
const AUDIO_LBA: u64 = 4;
const AUDIO_LBA_BACKUP: u64 = 5;
const AUDIO_OFF_VER: usize = 8;
const AUDIO_OFF_VOL: usize = 12;
const AUDIO_OFF_MUTE: usize = 16;
const AUDIO_OFF_SUM: usize = 20;

fn audio_ok(buf: &[u8; 512]) -> bool {
    &buf[0..8] == AUDIO_MAGIC
        && rd32(buf, AUDIO_OFF_VER) == 1
        && rd32(buf, AUDIO_OFF_SUM) == sum_n(buf, AUDIO_OFF_SUM)
        && rd32(buf, AUDIO_OFF_VOL) <= 4
        && rd32(buf, AUDIO_OFF_MUTE) <= 1
}

/// 读取 HDA 音量/静音设置：优先 LBA4 主副本，损坏/缺失回退 LBA5 备份；返回 (音量0..4, 静音, 副本1/2)。
pub fn audio_load() -> Option<(u8, bool, u8)> {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(v) => v,
            None => return None,
        };
        if d.sectors < AUDIO_LBA_BACKUP + 1 {
            return None;
        }
        let mut i = 0usize;
        while i < 2 {
            let lba = if i == 0 { AUDIO_LBA } else { AUDIO_LBA_BACKUP };
            let mut buf = [0u8; 512];
            if ata::read(d, lba, &mut buf) && audio_ok(&buf) {
                let vol = rd32(&buf, AUDIO_OFF_VOL) as u8;
                let mute = rd32(&buf, AUDIO_OFF_MUTE) != 0;
                crate::hda::restore_settings(vol, mute);
                crate::desktop::slog("[audio] loaded vol=");
                crate::desktop::slogu(vol as u64);
                crate::desktop::slog(" mute=");
                crate::desktop::slogu(mute as u64);
                crate::desktop::slog(" copy=");
                crate::desktop::slogu((i + 1) as u64);
                crate::desktop::slog("\n");
                return Some((vol, mute, (i + 1) as u8));
            }
            i += 1;
        }
        crate::desktop::slog("[audio] defaults vol=4 mute=0\n");
        None
    }
}

/// 写入 HDA 音量/静音：先备份 LBA5 再主 LBA4，并逐扇区回读校验（双副本）。
pub fn audio_save() -> bool {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(v) => v,
            None => return false,
        };
        if d.sectors < AUDIO_LBA_BACKUP + 1 {
            return false;
        }
        let mut buf = [0u8; 512];
        buf[0..8].copy_from_slice(AUDIO_MAGIC);
        wr32(&mut buf, AUDIO_OFF_VER, 1);
        wr32(&mut buf, AUDIO_OFF_VOL, crate::hda::volume().min(4) as u32);
        wr32(&mut buf, AUDIO_OFF_MUTE, crate::hda::mute() as u32);
        let s = sum_n(&buf, AUDIO_OFF_SUM);
        wr32(&mut buf, AUDIO_OFF_SUM, s);
        let mut ok = true;
        let mut i = 0usize;
        while i < 2 {
            let lba = if i == 0 { AUDIO_LBA_BACKUP } else { AUDIO_LBA };
            if !ata::write(d, lba, &buf) {
                ok = false;
            } else {
                let mut rb = [0u8; 512];
                if !ata::read(d, lba, &mut rb) || rb != buf {
                    ok = false;
                }
            }
            i += 1;
        }
        crate::desktop::slog("[audio] saved vol=");
        crate::desktop::slogu(crate::hda::volume() as u64);
        crate::desktop::slog(" mute=");
        crate::desktop::slogu(crate::hda::mute() as u64);
        crate::desktop::slog(" dual=");
        crate::desktop::slogu(ok as u64);
        crate::desktop::slog("\n");
        ok
    }
}

// 可选功能已安装状态（配置盘 LBA6 主副本 + LBA7 备份副本；位于音频 LBA4/5 之后、WFA LBA16 之前）
const OPT_MAGIC: &[u8; 8] = b"WFOPT001";
const OPT_LBA: u64 = 6;
const OPT_LBA_BACKUP: u64 = 7;
const OPT_OFF_VER: usize = 8;
const OPT_OFF_MASK: usize = 12;
const OPT_OFF_SUM: usize = 16;
static mut OPT_MASK: u32 = 0;

fn opt_ok(buf: &[u8; 512]) -> bool {
    &buf[0..8] == OPT_MAGIC
        && rd32(buf, OPT_OFF_VER) == 1
        && rd32(buf, OPT_OFF_SUM) == sum_n(buf, OPT_OFF_SUM)
        && (rd32(buf, OPT_OFF_MASK) & !0xFu32) == 0
}

/// 读取可选功能已安装位图：LBA6 主副本损坏/缺失回退 LBA7 备份；无配置盘时默认 0。
pub fn opt_load() -> u32 {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(v) => v,
            None => { OPT_MASK = 0; return 0; }
        };
        if d.sectors < OPT_LBA_BACKUP + 1 {
            OPT_MASK = 0;
            return 0;
        }
        let mut i = 0usize;
        while i < 2 {
            let lba = if i == 0 { OPT_LBA } else { OPT_LBA_BACKUP };
            let mut buf = [0u8; 512];
            if ata::read(d, lba, &mut buf) && opt_ok(&buf) {
                OPT_MASK = rd32(&buf, OPT_OFF_MASK);
                crate::desktop::slog("[opt] loaded mask=");
                crate::desktop::slogu(OPT_MASK as u64);
                crate::desktop::slog(" copy=");
                crate::desktop::slogu((i + 1) as u64);
                crate::desktop::slog("\n");
                return OPT_MASK;
            }
            i += 1;
        }
        OPT_MASK = 0;
        crate::desktop::slog("[opt] defaults mask=0\n");
        0
    }
}

pub fn opt_mask() -> u32 {
    unsafe { OPT_MASK }
}

/// 保存可选功能已安装位图（先备份 LBA7 再主 LBA6，回读校验）。
pub fn opt_save() -> bool {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(v) => v,
            None => return false,
        };
        if d.sectors < OPT_LBA_BACKUP + 1 {
            return false;
        }
        let m = crate::sh::mask() & 0xF;
        let mut buf = [0u8; 512];
        buf[0..8].copy_from_slice(OPT_MAGIC);
        wr32(&mut buf, OPT_OFF_VER, 1);
        wr32(&mut buf, OPT_OFF_MASK, m);
        let s = sum_n(&buf, OPT_OFF_SUM);
        wr32(&mut buf, OPT_OFF_SUM, s);
        let mut ok = true;
        let mut i = 0usize;
        while i < 2 {
            let lba = if i == 0 { OPT_LBA_BACKUP } else { OPT_LBA };
            if !ata::write(d, lba, &buf) {
                ok = false;
            } else {
                let mut rb = [0u8; 512];
                if !ata::read(d, lba, &mut rb) || rb != buf {
                    ok = false;
                }
            }
            i += 1;
        }
        OPT_MASK = m;
        crate::desktop::slog("[opt] saved mask=");
        crate::desktop::slogu(m as u64);
        crate::desktop::slog(" dual=");
        crate::desktop::slogu(ok as u64);
        crate::desktop::slog("\n");
        ok
    }
}

// WFA 包体持久化区（配置盘 LBA 16 起，5 个 64KB 槽位；与配置扇区互不影响）
// 每槽：LBA0 = 头部扇区（WFPK0001 + 长度/名称/文件名/SHA-256），LBA1.. = 包体原文。
const PKG_MAGIC: &[u8; 8] = b"WFPK0001";
const PKG_AREA_LBA: u64 = 16;
const PKG_SLOT_SECS: u64 = 128;
const PKG_SLOTS: usize = 5;
const PKG_EXTRA_LBA: u64 = 1170; // 位于用户文件元数据 LBA1169 之后的空闲区，1MB 配置盘可用第 6 暂存槽
const PKG_HDR: usize = 512;
const PKG_MAX: usize = (PKG_SLOT_SECS as usize - 1) * 512;
const POFF_LEN: usize = 12;
const POFF_ID: usize = 16;
const POFF_IDLEN: usize = 44;
const POFF_NAME: usize = 45;
const POFF_NAMELEN: usize = 73;
const POFF_FNAME: usize = 74;
const POFF_FNAMELEN: usize = 138;
const POFF_SHA: usize = 148;
const POFF_GEN: usize = 180;

fn pkg_lba(slot: usize) -> u64 {
    if slot < PKG_SLOTS {
        PKG_AREA_LBA + slot as u64 * PKG_SLOT_SECS
    } else {
        PKG_EXTRA_LBA + (slot - PKG_SLOTS) as u64 * PKG_SLOT_SECS
    }
}

fn pkg_nslots(d: &Disk) -> usize {
    if d.sectors >= PKG_EXTRA_LBA + PKG_SLOT_SECS { PKG_SLOTS + 1 } else { PKG_SLOTS }
}

fn pkg_area_ok(d: &Disk) -> bool {
    d.sectors >= PKG_AREA_LBA + PKG_SLOTS as u64 * PKG_SLOT_SECS
}

/// 把已安装 WFA 包体写入配置盘（crash-safe：数据先写+回读校验，再写头部提交；更新优先用空槽，提交后擦旧槽）
pub fn pkg_save(id: &[u8], name: &[u8], fname: &[u8], data: &[u8]) -> bool {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(d) => d,
            None => return false,
        };
        if !pkg_area_ok(d) || data.is_empty() || data.len() > PKG_MAX {
            crate::desktop::slog("[pkg] save skipped (disk too small or package too large)\n");
            return false;
        }
        let mut old_slot = usize::MAX;
        let mut empty = usize::MAX;
        let mut max_gen = 0u32;
        let nslots = pkg_nslots(d);
        let mut i = 0usize;
        let mut h = [0u8; 512];
        while i < nslots {
            if ata::read(d, pkg_lba(i), &mut h) && &h[0..8] == PKG_MAGIC {
                let g = rd32(&h, POFF_GEN);
                if g > max_gen { max_gen = g; }
                let il = (h[POFF_IDLEN] as usize).min(28);
                if il == id.len() && &h[POFF_ID..POFF_ID + il] == id {
                    old_slot = i;
                }
            } else if empty == usize::MAX {
                empty = i;
            }
            i += 1;
        }
        let target = if empty != usize::MAX {
            empty
        } else if old_slot != usize::MAX {
            old_slot
        } else {
            crate::desktop::slog("[pkg] save failed: no free slot\n");
            return false;
        };
        // 1) 先写数据区并逐扇区回读校验（此阶段旧头部仍指向旧包，崩溃不会破坏旧包）
        let data_lba = pkg_lba(target) + 1;
        let mut off = 0usize;
        let mut sec = 0usize;
        while off < data.len() {
            let mut b = [0u8; 512];
            let n = (data.len() - off).min(512);
            b[..n].copy_from_slice(&data[off..off + n]);
            if !ata::write(d, data_lba + sec as u64, &b) {
                crate::desktop::slog("[pkg] data write failed\n");
                return false;
            }
            off += n;
            sec += 1;
        }
        let mut ok = true;
        let mut rb = [0u8; 512];
        off = 0;
        sec = 0;
        while off < data.len() {
            if !ata::read(d, data_lba + sec as u64, &mut rb) {
                ok = false;
                break;
            }
            let n = (data.len() - off).min(512);
            if &rb[..n] != &data[off..off + n] {
                ok = false;
                break;
            }
            off += n;
            sec += 1;
        }
        if !ok {
            crate::desktop::slog("[pkg] data verify failed\n");
            return false;
        }
        // 2) 写头部最后提交（带递增 generation 供多副本选择）
        let mut hdr = [0u8; 512];
        hdr[0..8].copy_from_slice(PKG_MAGIC);
        wr32(&mut hdr, 8, 1);
        wr32(&mut hdr, POFF_LEN, data.len() as u32);
        let il = id.len().min(28);
        hdr[POFF_ID..POFF_ID + il].copy_from_slice(&id[..il]);
        hdr[POFF_IDLEN] = il as u8;
        let nl = name.len().min(28);
        hdr[POFF_NAME..POFF_NAME + nl].copy_from_slice(&name[..nl]);
        hdr[POFF_NAMELEN] = nl as u8;
        let fl = fname.len().min(64);
        hdr[POFF_FNAME..POFF_FNAME + fl].copy_from_slice(&fname[..fl]);
        hdr[POFF_FNAMELEN] = fl as u8;
        let sha = crate::crypto::sha256(data);
        hdr[POFF_SHA..POFF_SHA + 32].copy_from_slice(&sha);
        wr32(&mut hdr, POFF_GEN, max_gen.wrapping_add(1));
        if !ata::write(d, pkg_lba(target), &hdr) {
            crate::desktop::slog("[pkg] header write failed\n");
            return false;
        }
        let mut hrb = [0u8; 512];
        if !ata::read(d, pkg_lba(target), &mut hrb) || hrb != hdr {
            crate::desktop::slog("[pkg] header verify failed\n");
            return false;
        }
        // 3) 提交成功后擦除旧槽头部（防双副本长期并存；崩溃在两者之间时按 gen 选新包）
        if old_slot != usize::MAX && old_slot != target {
            let z = [0u8; 512];
            if ata::write(d, pkg_lba(old_slot), &z) {
                crate::desktop::slog("[pkg] old slot erased=");
                crate::desktop::slogu(old_slot as u64);
                crate::desktop::slog("\n");
            }
        }
        crate::desktop::slog("[pkg] saved slot=");
        crate::desktop::slogu(target as u64);
        crate::desktop::slog(" gen=");
        crate::desktop::slogu(max_gen.wrapping_add(1) as u64);
        crate::desktop::slog(" len=");
        crate::desktop::slogu(data.len() as u64);
        crate::desktop::slog(" verify=1 name=");
        crate::desktop::slog(name_str(name));
        crate::desktop::slog("\n");
        true
    }
}

fn name_str(b: &[u8]) -> &str {
    core::str::from_utf8(b).unwrap_or("?")
}

/// 按磁盘上的原始文件名寻找持久化包体；扫描所有槽位，跳过坏 SHA，优先 generation 最高者。
pub fn pkg_load_named(fname: &[u8], out: &mut [u8; 65536]) -> Option<usize> {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(d) => d,
            None => return None,
        };
        if !pkg_area_ok(d) || fname.is_empty() || fname.len() > 64 {
            return None;
        }
        let mut best_slot = usize::MAX;
        let mut best_gen = 0u32;
        let mut best_len = 0usize;
        let nslots = pkg_nslots(d);
        let mut i = 0usize;
        let mut h = [0u8; 512];
        let mut best_data = [0u8; 65536];
        while i < nslots {
            if ata::read(d, pkg_lba(i), &mut h) && &h[0..8] == PKG_MAGIC {
                let fl = (h[POFF_FNAMELEN] as usize).min(64);
                if fl == fname.len() && &h[POFF_FNAME..POFF_FNAME + fl] == fname {
                    let len = rd32(&h, POFF_LEN) as usize;
                    if len > PKG_MAX || len == 0 {
                        i += 1;
                        continue;
                    }
                    let mut tmp = [0u8; 65536];
                    let mut off = 0usize;
                    let mut sec = 0u64;
                    let mut read_ok = true;
                    while off < len {
                        let mut b = [0u8; 512];
                        if !ata::read(d, pkg_lba(i) + 1 + sec, &mut b) {
                            read_ok = false;
                            break;
                        }
                        let n = (len - off).min(512);
                        tmp[off..off + n].copy_from_slice(&b[..n]);
                        off += n;
                        sec += 1;
                    }
                    if !read_ok {
                        crate::desktop::slog("[pkg] slot read failed, skipped\n");
                    } else {
                        let sha = crate::crypto::sha256(&tmp[..len]);
                        if sha[..] != h[POFF_SHA..POFF_SHA + 32] {
                            crate::desktop::slog("[pkg] slot hash mismatch, skipped\n");
                        } else {
                            let g = rd32(&h, POFF_GEN);
                            if best_slot == usize::MAX || g > best_gen || (g == best_gen && i > best_slot) {
                                best_slot = i;
                                best_gen = g;
                                best_len = len;
                                best_data[..len].copy_from_slice(&tmp[..len]);
                            }
                        }
                    }
                }
            }
            i += 1;
        }
        if best_slot == usize::MAX {
            return None;
        }
        out[..best_len].copy_from_slice(&best_data[..best_len]);
        crate::desktop::slog("[wfa] package restored from config disk slot=");
        crate::desktop::slogu(best_slot as u64);
        crate::desktop::slog(" gen=");
        crate::desktop::slogu(best_gen as u64);
        crate::desktop::slog(" len=");
        crate::desktop::slogu(best_len as u64);
        crate::desktop::slog(" name=");
        crate::desktop::slog(name_str(fname));
        crate::desktop::slog("\n");
        Some(best_len)
    }
}

/// 卸载时擦除该 id 的所有持久化包体头部（数据区保留但不再可加载）。
pub fn pkg_erase(id: &[u8]) -> bool {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(d) => d,
            None => return false,
        };
        if !pkg_area_ok(d) || id.is_empty() {
            return false;
        }
        let nslots = pkg_nslots(d);
        let mut i = 0usize;
        let mut h = [0u8; 512];
        let mut any = false;
        while i < nslots {
            if ata::read(d, pkg_lba(i), &mut h) && &h[0..8] == PKG_MAGIC {
                let il = (h[POFF_IDLEN] as usize).min(28);
                if il == id.len() && &h[POFF_ID..POFF_ID + il] == id {
                    let z = [0u8; 512];
                    if ata::write(d, pkg_lba(i), &z) {
                        crate::desktop::slog("[pkg] erased slot=");
                        crate::desktop::slogu(i as u64);
                        crate::desktop::slog(" id=");
                        crate::desktop::slog(name_str(id));
                        crate::desktop::slog("\n");
                        any = true;
                    }
                }
            }
            i += 1;
        }
        any
    }
}

/// 磁盘上当前有效的 WFA 包体数量（启动日志用）。
pub fn pkg_count() -> usize {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(d) => d,
            None => return 0,
        };
        if !pkg_area_ok(d) {
            return 0;
        }
        let mut n = 0usize;
        let nslots = pkg_nslots(d);
        let mut i = 0usize;
        let mut h = [0u8; 512];
        while i < nslots {
            if ata::read(d, pkg_lba(i), &mut h) && &h[0..8] == PKG_MAGIC {
                n += 1;
            }
            i += 1;
        }
        n
    }
}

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

fn cfg_ok(buf: &[u8; 512]) -> bool {
    if &buf[0..8] != MAGIC {
        return false;
    }
    match rd32(buf, OFF_VER) {
        1 => rd32(buf, OFF_SUM) == sum_n(buf, OFF_SUM),
        2 => rd32(buf, OFF_SUM2) == sum_n(buf, OFF_SUM2),
        3 => rd32(buf, OFF_SUM3) == sum_n(buf, OFF_SUM3),
        _ => false,
    }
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
        if !cfg_ok(&buf) && d.sectors >= CFG_LBA_BACKUP + 1 {
            let mut bb = [0u8; 512];
            if ata::read(&d, CFG_LBA_BACKUP, &mut bb) && cfg_ok(&bb) {
                buf = bb;
                crate::desktop::slog("[cfg] primary invalid, loaded backup LBA3\n");
            }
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
        let mut dual = true;
        if d.sectors >= CFG_LBA_BACKUP + 1 {
            if !ata::write(d, CFG_LBA_BACKUP, &buf) {
                dual = false;
            } else {
                let mut rb = [0u8; 512];
                if !ata::read(d, CFG_LBA_BACKUP, &mut rb) || rb != buf {
                    dual = false;
                }
            }
        }
        let mut primary_ok = false;
        if ata::write(d, 0, &buf) {
            let mut rb = [0u8; 512];
            primary_ok = ata::read(d, 0, &mut rb) && rb == buf;
            if !primary_ok {
                crate::desktop::slog("[cfg] primary verify failed\n");
            }
        }
        if primary_ok {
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
            crate::desktop::slog(" dual=");
            crate::desktop::slogu(dual as u64);
            crate::desktop::slog("\n");
        } else {
            crate::desktop::slog("[cfg] save failed\n");
        }
    }
}

// 持久用户文件区（配置盘 LBA 656 起，避开 LBA 0/3 配置、LBA 1/2 记事本、LBA 16..655 WFA 槽）
// 8 个 32KB 数据槽 + 双副本元数据（LBA 1168 主 / 1169 备）；数据先写并回读校验，再切换双副本元数据。
// 仅用于 ASCII 用户文本文件（.txt/.md/.log 等），不覆盖系统文件，不持久化可执行文件。
const UF_MAGIC: &[u8; 8] = b"WFUF0001";
const UF_DATA_LBA: u64 = 656;
const UF_SLOT_SECS: u64 = 64;
pub const UF_SLOTS: usize = 8;
const UF_MAX: usize = 32 * 1024;
const UF_META_LBA: u64 = UF_DATA_LBA + UF_SLOTS as u64 * UF_SLOT_SECS;
const UF_META_BAK: u64 = UF_META_LBA + 1;
const UF_END: u64 = UF_META_BAK + 1;
const UF_ENTS_OFF: usize = 24;
const UF_ENT_SZ: usize = 48;
const UF_NAME_MAX: usize = 24;

#[derive(Clone, Copy)]
struct UfEnt {
    used: bool,
    slot: u8,
    len: u32,
    sum: u32,
    name: [u8; UF_NAME_MAX],
    nlen: u8,
}

const UF0: UfEnt = UfEnt { used: false, slot: 0, len: 0, sum: 0, name: [0; UF_NAME_MAX], nlen: 0 };
static mut UF: [UfEnt; UF_SLOTS] = [UF0; UF_SLOTS];
static mut UF_GEN: u32 = 0;
static mut UF_READY: bool = false;

fn uf_sum(bytes: &[u8]) -> u32 {
    let mut s = 0x811c_9dc5u32;
    let mut i = 0usize;
    while i < bytes.len() {
        s ^= bytes[i] as u32;
        s = s.wrapping_mul(0x0100_0193);
        i += 1;
    }
    s
}

fn uf_meta_sum(b: &[u8; 512]) -> u32 {
    let mut s = 0x811c_9dc5u32;
    let mut i = 0usize;
    while i < 512 {
        let v = if i >= 16 && i < 20 { 0 } else { b[i] as u32 };
        s ^= v;
        s = s.wrapping_mul(0x0100_0193);
        i += 1;
    }
    s
}

fn uf_name_ok(nm: &str) -> bool {
    let b = nm.as_bytes();
    if b.is_empty() || b.len() > UF_NAME_MAX || b[0] == b'.' || b[b.len() - 1] == b'.' {
        return false;
    }
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        if !(c.is_ascii_alphanumeric() || c == b'.' || c == b'_' || c == b'-') {
            return false;
        }
        i += 1;
    }
    let n = b.len();
    if n >= 4 {
        let s = &b[n - 4..n];
        if s.eq_ignore_ascii_case(b".wfx") || s.eq_ignore_ascii_case(b".exe") || s.eq_ignore_ascii_case(b".wfa") {
            return false;
        }
    }
    true
}

fn uf_ent_name<'a>(e: &'a UfEnt) -> Option<&'a str> {
    if !e.used || e.nlen as usize > UF_NAME_MAX || e.nlen == 0 {
        return None;
    }
    core::str::from_utf8(&e.name[..e.nlen as usize]).ok()
}

fn uf_read_meta_lba(d: &Disk, lba: u64) -> Option<(u32, [UfEnt; UF_SLOTS])> {
    let mut buf = [0u8; 512];
    if !ata::read(d, lba, &mut buf) || &buf[0..8] != UF_MAGIC {
        return None;
    }
    if rd32(&buf, 16) != uf_meta_sum(&buf) {
        return None;
    }
    let gen = rd32(&buf, 8);
    let cnt = rd32(&buf, 12) as usize;
    if cnt > UF_SLOTS {
        return None;
    }
    let mut out = [UF0; UF_SLOTS];
    let mut i = 0usize;
    while i < cnt {
        let o = UF_ENTS_OFF + i * UF_ENT_SZ;
        let used = rd32(&buf, o) != 0;
        let slot = rd32(&buf, o + 4);
        let len = rd32(&buf, o + 8);
        let sum = rd32(&buf, o + 12);
        let nlen = buf[o + 40] as usize;
        if !used || slot >= UF_SLOTS as u32 || len > UF_MAX as u32 || nlen == 0 || nlen > UF_NAME_MAX {
            return None;
        }
        let mut name = [0u8; UF_NAME_MAX];
        name[..nlen].copy_from_slice(&buf[o + 16..o + 16 + nlen]);
        let nm = core::str::from_utf8(&name[..nlen]).ok()?;
        if !uf_name_ok(nm) {
            return None;
        }
        out[i] = UfEnt { used: true, slot: slot as u8, len, sum, name, nlen: nlen as u8 };
        i += 1;
    }
    Some((gen, out))
}

fn uf_meta_best(d: &Disk) -> (u32, [UfEnt; UF_SLOTS], bool) {
    let p = uf_read_meta_lba(d, UF_META_LBA);
    let b = uf_read_meta_lba(d, UF_META_BAK);
    match (p, b) {
        (Some(a), Some(bb)) => {
            if a.0 >= bb.0 {
                (a.0, a.1, false)
            } else {
                (bb.0, bb.1, true)
            }
        }
        (Some(a), None) => (a.0, a.1, false),
        (None, Some(bb)) => (bb.0, bb.1, true),
        (None, None) => (0, [UF0; UF_SLOTS], false),
    }
}

fn uf_write_meta(d: &Disk, gen: u32, ents: &[UfEnt; UF_SLOTS]) -> bool {
    let mut buf = [0u8; 512];
    buf[0..8].copy_from_slice(UF_MAGIC);
    wr32(&mut buf, 8, gen);
    let mut n = 0usize;
    let mut i = 0usize;
    while i < UF_SLOTS {
        if ents[i].used {
            let o = UF_ENTS_OFF + n * UF_ENT_SZ;
            wr32(&mut buf, o, 1);
            wr32(&mut buf, o + 4, ents[i].slot as u32);
            wr32(&mut buf, o + 8, ents[i].len);
            wr32(&mut buf, o + 12, ents[i].sum);
            let nl = ents[i].nlen as usize;
            buf[o + 16..o + 16 + nl].copy_from_slice(&ents[i].name[..nl]);
            buf[o + 40] = nl as u8;
            n += 1;
        }
        i += 1;
    }
    wr32(&mut buf, 12, n as u32);
    wr32(&mut buf, 16, 0);
    let s = uf_meta_sum(&buf);
    wr32(&mut buf, 16, s);
    let mut bak_ok = false;
    if ata::write(d, UF_META_BAK, &buf) {
        let mut rb = [0u8; 512];
        bak_ok = ata::read(d, UF_META_BAK, &mut rb) && rb == buf;
    }
    let mut pri_ok = false;
    if ata::write(d, UF_META_LBA, &buf) {
        let mut rb = [0u8; 512];
        pri_ok = ata::read(d, UF_META_LBA, &mut rb) && rb == buf;
    }
    crate::desktop::slog("[uf] meta gen=");
    crate::desktop::slogu(gen as u64);
    crate::desktop::slog(" primary=");
    crate::desktop::slogu(pri_ok as u64);
    crate::desktop::slog(" backup=");
    crate::desktop::slogu(bak_ok as u64);
    crate::desktop::slog("\n");
    bak_ok
}

fn uf_slot_lba(slot: usize) -> u64 {
    UF_DATA_LBA + slot as u64 * UF_SLOT_SECS
}

fn uf_write_data(d: &Disk, slot: usize, data: &[u8]) -> bool {
    let mut off = 0usize;
    let mut sb = 0usize;
    while off < data.len() {
        let mut buf = [0u8; 512];
        let n = (data.len() - off).min(512);
        buf[..n].copy_from_slice(&data[off..off + n]);
        let lba = uf_slot_lba(slot) + sb as u64;
        if !ata::write(d, lba, &buf) {
            return false;
        }
        let mut rb = [0u8; 512];
        if !ata::read(d, lba, &mut rb) || rb != buf {
            return false;
        }
        off += n;
        sb += 1;
    }
    true
}

fn uf_verify_data(d: &Disk, slot: usize, len: usize, sum: u32) -> bool {
    if len > UF_MAX {
        return false;
    }
    let mut h = 0x811c_9dc5u32;
    let mut off = 0usize;
    let mut sb = 0usize;
    while off < len {
        let mut buf = [0u8; 512];
        if !ata::read(d, uf_slot_lba(slot) + sb as u64, &mut buf) {
            return false;
        }
        let n = (len - off).min(512);
        let mut k = 0usize;
        while k < n {
            h ^= buf[k] as u32;
            h = h.wrapping_mul(0x0100_0193);
            k += 1;
        }
        off += n;
        sb += 1;
    }
    h == sum
}

/// 启动时把配置盘上的持久用户文件恢复到内存 WFS 并登记到静态目录；返回成功加载数量。
pub fn uf_init() -> usize {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(v) => v,
            None => return 0,
        };
        if d.sectors < UF_END {
            crate::desktop::slog("[uf] disabled: config disk too small\n");
            return 0;
        }
        let (gen, ents, from_bak) = uf_meta_best(d);
        if from_bak {
            crate::desktop::slog("[uf] primary metadata bad, using backup\n");
        }
        let w = crate::wfs::Wfs::new(crate::main_ramdisk());
        let mut good = [UF0; UF_SLOTS];
        let mut n = 0usize;
        let mut loaded = 0usize;
        let mut i = 0usize;
        while i < UF_SLOTS {
            if ents[i].used {
                let nm = match uf_ent_name(&ents[i]) {
                    Some(v) => v,
                    None => { i += 1; continue; }
                };
                if !uf_verify_data(d, ents[i].slot as usize, ents[i].len as usize, ents[i].sum) {
                    crate::desktop::slog("[uf] bad data skipped: ");
                    crate::desktop::slog(nm);
                    crate::desktop::slog("\n");
                    i += 1;
                    continue;
                }
                if w.find(nm).is_some() {
                    crate::desktop::slog("[uf] skip existing name: ");
                    crate::desktop::slog(nm);
                    crate::desktop::slog("\n");
                    i += 1;
                    continue;
                }
                let mut data = [0u8; UF_MAX];
                let mut off = 0usize;
                let mut sb = 0usize;
                let mut okd = true;
                while off < ents[i].len as usize {
                    let mut buf = [0u8; 512];
                    if !ata::read(d, uf_slot_lba(ents[i].slot as usize) + sb as u64, &mut buf) {
                        okd = false;
                        break;
                    }
                    let m = (ents[i].len as usize - off).min(512);
                    data[off..off + m].copy_from_slice(&buf[..m]);
                    off += m;
                    sb += 1;
                }
                if okd && w.create(nm, &data[..ents[i].len as usize]) {
                    good[n] = ents[i];
                    n += 1;
                    loaded += 1;
                    crate::desktop::slog("[uf] loaded ");
                    crate::desktop::slog(nm);
                    crate::desktop::slog(" len=");
                    crate::desktop::slogu(ents[i].len as u64);
                    crate::desktop::slog("\n");
                } else {
                    crate::desktop::slog("[uf] restore failed: ");
                    crate::desktop::slog(nm);
                    crate::desktop::slog("\n");
                }
            }
            i += 1;
        }
        UF = good;
        UF_GEN = gen;
        UF_READY = true;
        crate::desktop::slog("[uf] loaded files=");
        crate::desktop::slogu(loaded as u64);
        crate::desktop::slog(" gen=");
        crate::desktop::slogu(gen as u64);
        crate::desktop::slog("\n");
        loaded
    }
}

pub fn uf_count() -> usize {
    unsafe {
        let mut n = 0usize;
        let mut i = 0usize;
        while i < UF_SLOTS {
            if UF[i].used { n += 1; }
            i += 1;
        }
        n
    }
}

pub fn uf_name(i: usize) -> &'static str {
    unsafe {
        if i >= UF_SLOTS || !UF[i].used {
            return "";
        }
        uf_ent_name(&UF[i]).unwrap_or("")
    }
}

pub fn uf_len(i: usize) -> usize {
    unsafe {
        if i >= UF_SLOTS || !UF[i].used {
            return 0;
        }
        UF[i].len as usize
    }
}

/// 新建持久用户文本文件（不覆盖已有文件/系统文件）；先写数据槽并回读校验，再提交双副本元数据。
pub fn uf_save(name: &str, data: &[u8]) -> bool {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(v) => v,
            None => {
                crate::desktop::slog("[uf] save failed: no config disk\n");
                return false;
            }
        };
        if d.sectors < UF_END {
            crate::desktop::slog("[uf] save failed: config disk too small\n");
            return false;
        }
        if !uf_name_ok(name) || data.len() > UF_MAX {
            crate::desktop::slog("[uf] save failed: bad name or too large\n");
            return false;
        }
        let w = crate::wfs::Wfs::new(crate::main_ramdisk());
        let mut existing = usize::MAX;
        let mut free_ent = usize::MAX;
        let mut used_slots = 0u32;
        let mut i = 0usize;
        while i < UF_SLOTS {
            if UF[i].used {
                used_slots |= 1 << UF[i].slot;
                if let Some(nm) = uf_ent_name(&UF[i]) {
                    if nm == name {
                        existing = i;
                    }
                }
            } else if free_ent == usize::MAX {
                free_ent = i;
            }
            i += 1;
        }
        if existing == usize::MAX && w.find(name).is_some() {
            crate::desktop::slog("[uf] save failed: system file name\n");
            return false;
        }
        if existing == usize::MAX && free_ent == usize::MAX {
            crate::desktop::slog("[uf] save failed: directory full\n");
            return false;
        }
        let mut slot = usize::MAX;
        let mut s = 0usize;
        while s < UF_SLOTS {
            if used_slots & (1 << s) == 0 {
                slot = s;
                break;
            }
            s += 1;
        }
        if slot == usize::MAX {
            crate::desktop::slog("[uf] save failed: no free slot\n");
            return false;
        }
        if !uf_write_data(d, slot, data) {
            crate::desktop::slog("[uf] save failed: data write/verify\n");
            return false;
        }
        if !w.create(name, data) {
            crate::desktop::slog("[uf] save failed: wfs create\n");
            return false;
        }
        let mut next = UF;
        let target = if existing != usize::MAX { existing } else { free_ent };
        let mut nm = [0u8; UF_NAME_MAX];
        let nl = name.as_bytes().len();
        nm[..nl].copy_from_slice(name.as_bytes());
        next[target] = UfEnt {
            used: true,
            slot: slot as u8,
            len: data.len() as u32,
            sum: uf_sum(data),
            name: nm,
            nlen: nl as u8,
        };
        let ng = UF_GEN.wrapping_add(1).max(1);
        if !uf_write_meta(d, ng, &next) {
            if existing == usize::MAX {
                w.remove(name);
            }
            crate::desktop::slog("[uf] save failed: metadata commit\n");
            return false;
        }
        UF = next;
        UF_GEN = ng;
        UF_READY = true;
        crate::desktop::slog(if existing == usize::MAX { "[uf] saved " } else { "[uf] updated " });
        crate::desktop::slog(name);
        crate::desktop::slog(" len=");
        crate::desktop::slogu(data.len() as u64);
        crate::desktop::slog(" slot=");
        crate::desktop::slogu(slot as u64);
        crate::desktop::slog("\n");
        true
    }
}

/// 删除持久用户文件（只允许删除用户目录中的文件，不能删系统文件）。
pub fn uf_delete(name: &str) -> bool {
    unsafe {
        let d = match &*(&raw const DISK) {
            Some(v) => v,
            None => return false,
        };
        if d.sectors < UF_END {
            return false;
        }
        let mut idx = usize::MAX;
        let mut i = 0usize;
        while i < UF_SLOTS {
            if UF[i].used {
                if let Some(nm) = uf_ent_name(&UF[i]) {
                    if nm == name {
                        idx = i;
                        break;
                    }
                }
            }
            i += 1;
        }
        if idx == usize::MAX {
            crate::desktop::slog("[uf] delete failed: not a user file\n");
            return false;
        }
        let mut next = UF;
        next[idx] = UF0;
        let ng = UF_GEN.wrapping_add(1).max(1);
        if !uf_write_meta(d, ng, &next) {
            return false;
        }
        UF = next;
        UF_GEN = ng;
        let w = crate::wfs::Wfs::new(crate::main_ramdisk());
        w.remove(name);
        crate::desktop::slog("[uf] deleted ");
        crate::desktop::slog(name);
        crate::desktop::slog("\n");
        true
    }
}
