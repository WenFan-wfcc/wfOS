// wfOS x64 · PE 导入表分析（兼容度评估：比对系统库桩的覆盖情况）
// 版权所有 (c) 2026 WenFan_wfcc
use crate::wfs::Wfs;
use crate::windll;

#[link_section = ".bigbss"]
static mut PB: [u8; 65536] = [0; 65536];

pub struct Rep {
    pub dlls: usize,
    pub total: usize,
    pub known: usize,
    pub missb: [[u8; 24]; 3],
    pub missl: [usize; 3],
    pub missn: usize,
    pub pe64: bool,
}

pub fn miss(r: &Rep, i: usize) -> &str {
    if i >= 3 {
        return "";
    }
    core::str::from_utf8(&r.missb[i][..r.missl[i]]).unwrap_or("")
}

fn put_miss(r: &mut Rep, s: &str) {
    if r.missn >= 3 {
        return;
    }
    let n = s.len().min(23);
    let k = r.missn;
    r.missb[k][..n].copy_from_slice(&s.as_bytes()[..n]);
    r.missl[k] = n;
    r.missn += 1;
}

fn r16(b: &[u8], o: usize) -> u16 {
    if o + 2 > b.len() {
        return 0;
    }
    u16::from_le_bytes([b[o], b[o + 1]])
}

fn r32(b: &[u8], o: usize) -> u32 {
    if o + 4 > b.len() {
        return 0;
    }
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn r64(b: &[u8], o: usize) -> u64 {
    if o + 8 > b.len() {
        return 0;
    }
    let mut v = [0u8; 8];
    v.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(v)
}

fn cstr<'a>(b: &'a [u8], o: usize) -> &'a str {
    if o >= b.len() {
        return "";
    }
    let mut e = o;
    while e < b.len() && e < o + 96 && b[e] != 0 {
        e += 1;
    }
    core::str::from_utf8(&b[o..e]).unwrap_or("")
}

fn rva2off(b: &[u8], rva: u32, nsec: usize, secat: usize) -> usize {
    let mut i = 0;
    while i < nsec && i < 32 {
        let o = secat + i * 40;
        let va = r32(b, o + 12);
        let vs = r32(b, o + 8).max(r32(b, o + 16));
        if rva >= va && rva < va.saturating_add(vs) {
            let raw = r32(b, o + 20);
            return (raw + (rva - va)) as usize;
        }
        i += 1;
    }
    0
}

pub fn scan(name: &str) -> Option<Rep> {
    let w = Wfs::new(crate::main_ramdisk());
    if !w.valid() {
        return None;
    }
    let ino = w.find(name)?;
    let b = unsafe { &*core::ptr::addr_of!(PB) };
    let n = w.read(ino, b.as_ptr() as *mut u8, b.len());
    if n < 0x80 {
        return None;
    }
    let b = &b[..n];
    if r16(b, 0) != 0x5A4D {
        return None;
    }
    let pe = r32(b, 0x3C) as usize;
    if pe + 24 > b.len() || r32(b, pe) != 0x0000_4550 {
        return None;
    }
    let nsec = r16(b, pe + 6) as usize;
    let optsz = r16(b, pe + 20) as usize;
    let optat = pe + 24;
    if optat + optsz > b.len() || optsz < 0x60 {
        return None;
    }
    let magic = r16(b, optat);
    let pe64 = magic == 0x20B;
    let dd = if pe64 { optat + 0x70 } else { optat + 0x60 };
    let secat = optat + optsz;
    let irva = r32(b, dd + 8);
    if irva == 0 {
        return Some(Rep { dlls: 0, total: 0, known: 0, missb: [[0; 24]; 3], missl: [0; 3], missn: 0, pe64 });
    }
    let mut off = rva2off(b, irva, nsec, secat);
    if off == 0 || off >= b.len() {
        return None;
    }
    let mut rep = Rep { dlls: 0, total: 0, known: 0, missb: [[0; 24]; 3], missl: [0; 3], missn: 0, pe64 };
    let mut d = 0;
    while d < 24 && off + 20 <= b.len() {
        let oft = r32(b, off);
        let nm = r32(b, off + 12);
        let ft = r32(b, off + 16);
        if nm == 0 && oft == 0 && ft == 0 {
            break;
        }
        let no = rva2off(b, nm, nsec, secat);
        let dll = cstr(b, no);
        if dll.is_empty() {
            break;
        }
        rep.dlls += 1;
        let th = if oft != 0 { oft } else { ft };
        let mut to = rva2off(b, th, nsec, secat);
        let mut k = 0;
        while k < 256 && to + 8 <= b.len() {
            let v = if pe64 { r64(b, to) } else { r32(b, to) as u64 };
            if v == 0 {
                break;
            }
            let hi = if pe64 { 1u64 << 63 } else { 1u64 << 31 };
            if v & hi == 0 {
                let ho = rva2off(b, (v & 0xFFFF_FFFF) as u32 + 2, nsec, secat);
                let fname = cstr(b, ho);
                if !fname.is_empty() {
                    rep.total += 1;
                    if windll::resolve(dll, fname).is_some() {
                        rep.known += 1;
                    } else {
                        put_miss(&mut rep, fname);
                    }
                }
            } else {
                rep.total += 1;
                put_miss(&mut rep, "(按序号导入)");
            }
            k += 1;
            to += if pe64 { 8 } else { 4 };
        }
        d += 1;
        off += 20;
    }
    Some(rep)
}

static mut SUMS: [u8; 96] = [0; 96];
static mut SUML: usize = 0;
static mut SUMI: bool = false;

pub fn summary() -> &'static str {
    unsafe {
        if !SUMI {
            SUMI = true;
            let txt = match scan("demo.exe") {
                Some(r) => {
                    let p = pct(&r);
                    let mut out = [0u8; 96];
                    let mut k = 0;
                    let parts = ["兼容层实测：demo.exe 导入 ", ""];
                    let _ = parts;
                    let head = "本机实测兼容覆盖 ";
                    out[k..k + head.len()].copy_from_slice(head.as_bytes());
                    k += head.len();
                    let mut num = [0u8; 4];
                    let mut v = p;
                    let mut d = 0;
                    if v == 0 {
                        num[0] = b'0';
                        d = 1;
                    }
                    while v > 0 && d < 4 {
                        num[d] = b'0' + (v % 10) as u8;
                        v /= 10;
                        d += 1;
                    }
                    let mut x = 0;
                    while x < d {
                        out[k] = num[d - 1 - x];
                        k += 1;
                        x += 1;
                    }
                    out[k] = b'%';
                    k += 1;
                    let tail = "（导入项已接通/总项）";
                    let tl = tail.len().min(96 - k);
                    out[k..k + tl].copy_from_slice(&tail.as_bytes()[..tl]);
                    k += tl;
                    SUMS = out;
                    SUML = k;
                }
                None => {
                    let t = "本机兼容层已就绪，等待卷内 PE 程序";
                    let n = t.len().min(96);
                    SUMS[..n].copy_from_slice(&t.as_bytes()[..n]);
                    SUML = n;
                }
            };
            let _ = txt;
        }
        core::str::from_utf8(&SUMS[..SUML]).unwrap_or("")
    }
}

pub fn pct(r: &Rep) -> usize {
    if r.total == 0 {
        return 0;
    }
    r.known * 100 / r.total
}

pub fn selftest() -> (usize, usize) {
    let mut pass = 0;
    let mut fail = 0;
    let g = r16(&[], 0) == 0 && r32(&[], 0) == 0 && r64(&[], 0) == 0;
    if g {
        pass += 1;
    } else {
        fail += 1;
    }
    if cstr(&[], 0).is_empty() {
        pass += 1;
    } else {
        fail += 1;
    }
    if cstr(&[65, 66, 0, 67], 0) == "AB" {
        pass += 1;
    } else {
        fail += 1;
    }
    if rva2off(&[], 100, 0, 0) == 0 {
        pass += 1;
    } else {
        fail += 1;
    }
    let r = scan("demo.exe");
    let dok = match r {
        Some(v) => v.total > 0 && v.known <= v.total,
        None => true,
    };
    if dok {
        pass += 1;
    } else {
        fail += 1;
    }
    let r2 = scan("readme.txt");
    if r2.is_none() {
        pass += 1;
    } else {
        fail += 1;
    }
    (pass, fail)
}
