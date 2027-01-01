// wfOS x64 · 字体引擎（TTF glyf / CFF Type2 / OTF / TTC 全套）· WenFan_wfcc
use crate::desktop::Screen;
use crate::wfs::Wfs;

#[link_section = ".bigbss"]
struct Buf([u8; 262144]);

#[link_section = ".bigbss"]
static mut FBS: [Buf; 2] = [Buf([0; 262144]), Buf([0; 262144])];
static mut FS: [usize; 2] = [0, 0];
static mut OKS: [bool; 2] = [false, false];
static mut CUR: usize = 0;

struct Tab {
    cmap: usize,
    glyf: usize,
    loca: usize,
    hmtx: usize,
    nh: usize,
    upm: i32,
    long: bool,
    ng: usize,
    cff: usize,
    cs: usize,
    gsub: usize,
    gsubn: usize,
    lsubn: usize,
    privsz: usize,
    privof: usize,
    lsub: usize,
    fdarray: usize,
    fdsel: usize,
    nfd: usize,
    fdp: [(usize, usize, usize); 8],
    cid: bool,
}

const NILTAB: Tab = Tab { cmap: 0, glyf: 0, loca: 0, hmtx: 0, nh: 0, upm: 2048, long: false, ng: 0, cff: 0, cs: 0, gsub: 0, gsubn: 0, lsubn: 0, privsz: 0, privof: 0, lsub: 0, fdarray: 0, fdsel: 0, nfd: 0, fdp: [(0, 0, 0); 8], cid: false };

static mut TS: [Tab; 2] = [NILTAB, NILTAB];
static mut PTX: [i32; 900] = [0; 900];
static mut PTY: [i32; 900] = [0; 900];
static mut NP: usize = 0;
static mut CB: [u16; 80] = [0; 80];
static mut NC: usize = 0;
static mut GX: [i32; 480] = [0; 480];
static mut GY: [i32; 480] = [0; 480];
static mut GF: [u8; 480] = [0; 480];
static mut CX: [i32; 1400] = [0; 1400];
static mut CV: [u16; 2100] = [0; 2100];

fn b16(d: &[u8], o: usize) -> i32 {
    if o + 1 >= d.len() {
        return 0;
    }
    ((d[o] as i32) << 8) | d[o + 1] as i32
}
fn b16s(d: &[u8], o: usize) -> i32 {
    b16(d, o) as i16 as i32
}

fn u32_(d: &[u8], o: usize) -> usize {
    if o + 3 >= d.len() {
        return 0;
    }
    (d[o] as usize) << 24 | (d[o + 1] as usize) << 16 | (d[o + 2] as usize) << 8 | d[o + 3] as usize
}

fn idx(d: &[u8], o: usize) -> (usize, usize, usize) {
    let c = b16(d, o) as usize;
    if c == 0 {
        return (o + 2, 0, o + 2);
    }
    let sz = d[o + 2] as usize;
    if sz == 0 || sz > 4 {
        return (o + 2, 0, o + 2);
    }
    let ds = o + 3 + (c + 1) * sz;
    (ds, c, ds + offv(d, o + 3 + c * sz, sz) - 1)
}

fn offv(d: &[u8], o: usize, sz: usize) -> usize {
    let mut v = 0usize;
    let mut i = 0;
    while i < sz && o + i < d.len() {
        v = (v << 8) | d[o + i] as usize;
        i += 1;
    }
    v
}

fn idxi(d: &[u8], o: usize, i: usize) -> (usize, usize) {
    let (ds, c, _) = idx(d, o);
    if i >= c {
        return (0, 0);
    }
    let sz = d[o + 2] as usize;
    let a = ds + offv(d, o + 3 + i * sz, sz) - 1;
    let b = ds + offv(d, o + 3 + (i + 1) * sz, sz) - 1;
    (a, b.saturating_sub(a))
}

fn dict(d: &[u8], o: usize, len: usize, out: &mut [i32; 6]) {
    let mut st = [0i32; 16];
    let mut n = 0usize;
    let mut q = o;
    let e = (o + len).min(d.len());
    while q < e {
        let b = d[q];
        q += 1;
        if b == 28 && q + 1 < e {
            st[n.min(15)] = b16s(d, q);
            if n < 15 {
                n += 1;
            }
            q += 2;
        } else if b >= 32 && b <= 246 {
            if n < 15 {
                st[n] = b as i32 - 139;
                n += 1;
            }
        } else if b >= 247 && b <= 250 && q < e {
            if n < 15 {
                st[n] = (b as i32 - 247) * 256 + d[q] as i32 + 108;
                n += 1;
            }
            q += 1;
        } else if b >= 251 && b <= 254 && q < e {
            if n < 15 {
                st[n] = -(b as i32 - 251) * 256 - d[q] as i32 - 108;
                n += 1;
            }
            q += 1;
        } else if b == 29 && q + 3 < e {
            if n < 15 {
                st[n] = u32_(d, q) as i32;
                n += 1;
            }
            q += 4;
        } else if b == 12 && q < e {
            let op = 1200 + d[q] as i32;
            q += 1;
            if op == 1236 && n >= 1 {
                out[3] = st[0];
            } else if op == 1237 && n >= 1 {
                out[4] = st[0];
            }
            n = 0;
        } else if b <= 21 {
            match b {
                17 if n >= 1 => out[0] = st[0],
                18 if n >= 2 => {
                    out[1] = st[n - 2];
                    out[2] = st[n - 1];
                }
                19 if n >= 1 => out[5] = st[n - 1],
                _ => {}
            }
            n = 0;
        }
    }
}

fn cff_init(base: usize) -> bool {
    let d = d();
    if base + 4 > d.len() {
        return false;
    }
    let hs = d[base + 2] as usize;
    let (_, _, e1) = idx(d, base + hs);
    let (_, _, e2) = idx(d, e1);
    let (_, _, e3) = idx(d, e2);
    let (gsub, gsubn, ge) = idx(d, e3);
    let (to, tl) = idxi(d, e1, 0);
    if tl == 0 {
        return false;
    }
    let mut v = [0i32; 6];
    dict(d, to, tl, &mut v);
    if v[0] <= 0 {
        return false;
    }
    unsafe {
        let t = &mut TS[CUR];
        t.cff = base;
        t.cs = base + v[0] as usize;
        t.gsub = gsub;
        t.gsubn = gsubn;
        t.lsub = 0;
        t.lsubn = 0;
        if v[1] > 0 && v[2] > 0 {
            t.privof = base + v[2] as usize;
            t.privsz = v[1] as usize;
            let mut pv = [0i32; 6];
            dict(d, t.privof, t.privsz, &mut pv);
            if pv[5] > 0 {
                t.lsub = t.privof + pv[5] as usize;
                let (_, ln, _) = idx(d, t.lsub);
                t.lsubn = ln;
            }
        }
        t.nfd = 0;
        if v[3] > 0 {
            let fa = base + v[3] as usize;
            let (_, fc, _) = idx(d, fa);
            let mut i = 0;
            while i < fc && i < 8 {
                let (a, l) = idxi(d, fa, i);
                let mut dv = [0i32; 6];
                dict(d, a, l, &mut dv);
                let (mut po, mut ps, mut sb) = (0usize, 0usize, 0usize);
                if dv[1] > 0 && dv[2] > 0 {
                    po = base + dv[2] as usize;
                    ps = dv[1] as usize;
                    let mut pv = [0i32; 6];
                    dict(d, po, ps, &mut pv);
                    if pv[5] > 0 {
                        sb = po + pv[5] as usize;
                    }
                }
                t.fdp[i] = (po, ps, sb);
                i += 1;
            }
            t.nfd = fc;
        }
        if v[4] > 0 {
            t.fdsel = base + v[4] as usize;
        } else {
            t.fdsel = 0;
        }
        t.cid = t.nfd > 0;
    }
    true
}

pub fn load(name: &str) -> bool {
    load_at(0, name)
}

pub fn load2(name: &str) -> bool {
    load_at(1, name)
}

pub fn use_font(i: usize) {
    unsafe {
        CUR = i.min(1);
    }
}

fn load_at(slot: usize, name: &str) -> bool {
    unsafe {
        CUR = slot;
        let w = Wfs::new(crate::main_ramdisk());
        if !w.valid() {
            return false;
        }
        let ino = match w.find(name) {
            Some(v) => v,
            None => {
                return false;
            }
        };
        let n = w.read(ino, FBS[slot].0.as_mut_ptr(), FBS[slot].0.len());
        if n < 64 {
            return false;
        }
        FS[slot] = n;
        let d = &FBS[slot].0[..n];
        let mut so = 0usize;
        if &d[0..4] == b"ttcf" {
            if u32_(d, 8) == 0 {
                return false;
            }
            so = u32_(d, 12);
            if so + 12 > n {
                return false;
            }
        }
        let ver = &d[so..so + 4];
        let cfffont = ver == b"OTTO";
        if !cfffont && ver != b"\x00\x01\x00\x00" && ver != b"true" && ver != b"typ1" {
            return false;
        }
        let nt = b16(d, so + 4) as usize;
        let mut o = so + 12;
        let mut tab = Tab { cmap: 0, glyf: 0, loca: 0, hmtx: 0, nh: 0, upm: 2048, long: false, ng: 0, cff: 0, cs: 0, gsub: 0, gsubn: 0, lsubn: 0, privsz: 0, privof: 0, lsub: 0, fdarray: 0, fdsel: 0, nfd: 0, fdp: [(0, 0, 0); 8], cid: false };
        let (mut head, mut hhea, mut maxp, mut cff) = (0usize, 0usize, 0usize, 0usize);
        let mut i = 0;
        while i < nt {
            let tag = &d[o..o + 4];
            let off = u32_(d, o + 8);
            let len = u32_(d, o + 12);
            if off + len > n {
                return false;
            }
            match tag {
                b"cmap" => tab.cmap = off,
                b"glyf" => tab.glyf = off,
                b"loca" => tab.loca = off,
                b"hmtx" => tab.hmtx = off,
                b"head" => head = off,
                b"hhea" => hhea = off,
                b"maxp" => maxp = off,
                b"CFF " => cff = off,
                _ => {}
            }
            o += 16;
            i += 1;
        }
        if head == 0 || tab.cmap == 0 || tab.hmtx == 0 || (tab.glyf == 0 || tab.loca == 0) && cff == 0 {
            return false;
        }
        if tab.glyf == 0 || tab.loca == 0 {
            if cff == 0 || !cff_init(cff) {
                return false;
            }
            let c = &TS[slot];
            tab.cff = c.cff;
            tab.cs = c.cs;
            tab.gsub = c.gsub;
            tab.gsubn = c.gsubn;
            tab.privof = c.privof;
            tab.privsz = c.privsz;
            tab.lsub = c.lsub;
            tab.lsubn = c.lsubn;
            tab.fdarray = c.fdarray;
            tab.fdsel = c.fdsel;
            tab.nfd = c.nfd;
            tab.fdp = c.fdp;
            tab.cid = c.cid;
        }
        tab.upm = b16(d, head + 18);
        tab.long = b16(d, head + 50) == 1;
        tab.ng = b16(d, maxp + 4) as usize;
        tab.nh = b16(d, hhea + 34) as usize;
        TS[slot] = tab;
        OKS[slot] = true;
    }
    true
}

pub fn ready() -> bool {
    unsafe { OKS[CUR] }
}

fn tab() -> &'static Tab {
    unsafe { &TS[CUR] }
}

fn d() -> &'static [u8] {
    unsafe { &FBS[CUR].0[..FS[CUR]] }
}

pub fn gi(ch: char) -> Option<u16> {
    if !ready() {
        return None;
    }
    let b = d();
    let t = tab();
    let n = b16(b, t.cmap + 2) as usize;
    let mut o = t.cmap + 4;
    let mut i = 0;
    while i < n {
        let pid = b16(b, o) as usize;
        let eid = b16(b, o + 2) as usize;
        let off = t.cmap + u32_(b, o + 4);
        if off + 4 > b.len() {
            return None;
        }
        if (pid == 3 && (eid == 1 || eid == 10)) || pid == 0 {
            let fmt = b16(b, off);
            let c = ch as i32;
            if fmt == 4 {
                let segx2 = b16(b, off + 6) as usize;
                let seg = segx2 / 2;
                let ends = off + 14;
                let starts = ends + segx2 + 2;
                let deltas = starts + segx2;
                let ranges = deltas + segx2;
                let mut k = 0;
                while k < seg {
                    let e = b16(b, ends + k * 2);
                    if c <= e {
                        let s = b16(b, starts + k * 2);
                        if c < s {
                            return None;
                        }
                        let ro = b16(b, ranges + k * 2) as usize;
                        let dd = b16(b, deltas + k * 2);
                        if ro == 0 {
                            return Some(((c + dd) & 0xFFFF) as u16);
                        }
                        let g = b16(b, ranges + k * 2 + ro + (c - s) as usize * 2);
                        if g == 0 {
                            return None;
                        }
                        return Some(((g + dd) & 0xFFFF) as u16);
                    }
                    k += 1;
                }
            } else if fmt == 6 {
                let first = b16(b, off + 6);
                let cnt = b16(b, off + 8);
                if c >= first && c < first + cnt {
                    let g = b16(b, off + 10 + (c - first) as usize * 2);
                    if g != 0 {
                        return Some(g as u16);
                    }
                }
            } else if fmt == 12 {
                let ng = u32_(b, off + 12);
                let mut k = 0;
                while k < ng && off + 28 + k * 12 <= b.len() {
                    let s = u32_(b, off + 16 + k * 12) as i32;
                    let e = u32_(b, off + 20 + k * 12) as i32;
                    if c >= s && c <= e {
                        return Some((u32_(b, off + 24 + k * 12) as i32 + c - s) as u16);
                    }
                    k += 1;
                }
            }
        }
        o += 8;
        i += 1;
    }
    None
}

pub fn adv(g: u16, px: i32) -> i32 {
    if !ready() {
        return px;
    }
    let b = d();
    let t = tab();
    let mut k = g as usize;
    if t.nh > 0 && k >= t.nh {
        k = t.nh - 1;
    }
    let aw = b16(b, t.hmtx + k * 4);
    (aw * px + t.upm / 2) / t.upm
}

fn glyph_range(g: usize) -> (usize, usize) {
    let b = d();
    let t = tab();
    if g + 1 > t.ng {
        return (0, 0);
    }
    if t.long {
        (t.glyf + u32_(b, t.loca + g * 4), t.glyf + u32_(b, t.loca + g * 4 + 4))
    } else {
        (t.glyf + b16(b, t.loca + g * 2) as usize * 2, t.glyf + b16(b, t.loca + g * 2 + 2) as usize * 2)
    }
}

fn mark() {
    unsafe {
        if NC < 79 {
            CB[NC] = NP as u16;
            NC += 1;
        }
    }
}

fn add_pt(x: i32, y: i32) {
    unsafe {
        if NP < 899 {
            PTX[NP] = x;
            PTY[NP] = y;
            NP += 1;
        }
    }
}

fn line(x0: i32, y0: i32, x1: i32, y1: i32) {
    let n = ((x1 - x0).abs() + (y1 - y0).abs()) / 40 + 2;
    let mut i = 1;
    while i <= n {
        add_pt(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n);
        i += 1;
    }
}

fn quad(x0: i32, y0: i32, cx: i32, cy: i32, x1: i32, y1: i32) {
    let mut i = 1;
    while i <= 8 {
        let t = i;
        let u = 8 - i;
        let x = (u * u * x0 + 2 * u * t * cx + t * t * x1) / 64;
        let y = (u * u * y0 + 2 * u * t * cy + t * t * y1) / 64;
        add_pt(x, y);
        i += 1;
    }
}

fn simple(o: usize, nc: usize, k: i32, dx: i32, dy: i32) {
    unsafe {
    let b = d();
    let mut ends = [0usize; 64];
    let mut i = 0;
    while i < nc && i < 64 {
        ends[i] = b16(b, o + 10 + i * 2) as usize;
        i += 1;
    }
    let npt = ends[nc - 1] + 1;
    if npt > 480 {
        return;
    }
    let mut p = o + 10 + nc * 2;
    let il = b16(b, p) as usize;
    p += 2 + il;
    let mut i = 0;
    while i < npt && p < b.len() {
        let f = b[p];
        p += 1;
        GF[i] = f;
        i += 1;
        if f & 8 != 0 {
            let mut r = b[p];
            p += 1;
            while r > 0 && i < npt {
                GF[i] = f;
                i += 1;
                r -= 1;
            }
        }
    }
    let mut x = 0;
    let mut i = 0;
    while i < npt && p < b.len() {
        let f = GF[i];
        if f & 2 != 0 {
            let v = b[p] as i32;
            p += 1;
            x += if f & 16 != 0 { v } else { -v };
        } else if f & 16 == 0 {
            x += b16s(b, p);
            p += 2;
        }
        GX[i] = ((x + dx) * k) >> 16;
        i += 1;
    }
    let mut y = 0;
    let mut i = 0;
    while i < npt && p < b.len() {
        let f = GF[i];
        if f & 4 != 0 {
            let v = b[p] as i32;
            p += 1;
            y += if f & 32 != 0 { v } else { -v };
        } else if f & 32 == 0 {
            y += b16s(b, p);
            p += 2;
        }
        GY[i] = -(((y + dy) * k) >> 16);
        i += 1;
    }
    let mut c0 = 0usize;
    let mut ci = 0;
    while ci < nc && c0 <= ends[ci] && ends[ci] < npt {
        mark();
        let c1 = ends[ci];
        let mut i = c0;
        while i <= c1 {
            let a = i;
            let nb = if i == c1 { c0 } else { i + 1 };
            let (ax, ay, af) = (GX[a], GY[a], GF[a] & 1 != 0);
            let (bx, by, bf) = (GX[nb], GY[nb], GF[nb] & 1 != 0);
            if af {
                add_pt(ax, ay);
            }
            if af && bf {
                line(ax, ay, bx, by);
            } else if af && !bf {
                let nc2 = if nb == c1 { c0 } else { nb + 1 };
                let (cx2, cy2) = (GX[nc2], GY[nc2]);
                quad(ax, ay, bx, by, (bx + cx2) / 2, (by + cy2) / 2);
            } else if !af && bf {
                // 起点为控制点，由上一段处理
            } else {
                let mid = ((ax + bx) / 2, (ay + by) / 2);
                add_pt(mid.0, mid.1);
                line(mid.0, mid.1, bx, by);
            }
            i += 1;
        }
        c0 = c1 + 1;
        ci += 1;
    }
    }
}

fn add_f(x: f32, y: f32, k: i32) {
    add_pt(((x * k as f32) as i32) >> 16, -(((y * k as f32) as i32) >> 16));
}

fn cub(x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32, x3: f32, y3: f32, k: i32) {
    let mut i = 1;
    while i <= 12 {
        let t = i as f32 / 12.0;
        let u = 1.0 - t;
        let a = u * u * u;
        let b = 3.0 * u * u * t;
        let c = 3.0 * u * t * t;
        let e = t * t * t;
        add_f(a * x0 + b * x1 + c * x2 + e * x3, a * y0 + b * y1 + c * y2 + e * y3, k);
        i += 1;
    }
}

fn bias(n: usize) -> i32 {
    if n < 1240 {
        107
    } else if n < 33900 {
        1131
    } else {
        32768
    }
}

struct Cs {
    x: f32,
    y: f32,
    s: [f32; 48],
    n: usize,
    stems: i32,
}

fn cff_local(gid: usize) -> (usize, usize, usize, usize) {
    let t = tab();
    if t.nfd == 0 || t.fdsel == 0 {
        let (ln, _) = (t.lsubn, 0);
        return (t.lsub, ln, 0, 0);
    }
    let b = d();
    let f = b[t.fdsel];
    let mut fd = 0usize;
    if f == 0 {
        fd = b[t.fdsel + 1 + gid.min(70000)] as usize;
    } else if f == 3 {
        let nr = b16(b, t.fdsel + 1) as usize;
        let mut i = 0;
        let mut lo = 0usize;
        let mut hi = 0usize;
        while i < nr {
            let a = b16(b, t.fdsel + 3 + i * 3) as usize;
            let id = b[t.fdsel + 5 + i * 3] as usize;
            if i == 0 {
                lo = a;
            }
            if gid >= a {
                fd = id;
                lo = a;
            }
            hi = a;
            i += 1;
        }
        let _ = (lo, hi);
    }
    if fd >= t.nfd {
        fd = 0;
    }
    let (po, ps, sb) = t.fdp[fd];
    let mut n = 0usize;
    if ps > 0 && sb > 0 {
        let (_, c, _) = idx(b, sb);
        n = c;
    }
    let _ = po;
    (sb, n, 0, 0)
}

fn cff_run(cs: &mut Cs, off: usize, len: usize, k: i32, lsub: usize, lsubn: usize, gsub: usize, gsubn: usize, depth: u8) {
    if depth > 6 {
        return;
    }
    let b = d();
    let mut q = off;
    let e = off + len;
    let mut width = false;
    while q < e && q < b.len() {
        let v = b[q];
        q += 1;
        if v >= 32 && v <= 246 {
            if cs.n < 47 {
                cs.s[cs.n] = v as f32 - 139.0;
                cs.n += 1;
            }
        } else if v >= 247 && v <= 250 {
            if q < e && cs.n < 47 {
                cs.s[cs.n] = (v as i32 - 247) as f32 * 256.0 + b[q] as f32 + 108.0;
                cs.n += 1;
            }
            q += 1;
        } else if v >= 251 && v <= 254 {
            if q < e && cs.n < 47 {
                cs.s[cs.n] = -((v as i32 - 251) as f32 * 256.0 + b[q] as f32 + 108.0);
                cs.n += 1;
            }
            q += 1;
        } else if v == 28 {
            if q + 1 < e {
                cs.s[cs.n.min(47)] = b16s(b, q) as f32;
                if cs.n < 47 {
                    cs.n += 1;
                }
            }
            q += 2;
        } else if v == 255 {
            if q + 3 < e {
                let iv = u32_(b, q) as i32;
                cs.s[cs.n.min(47)] = iv as f32 / 65536.0;
                if cs.n < 47 {
                    cs.n += 1;
                }
            }
            q += 4;
        } else if v == 12 {
            if q >= e {
                return;
            }
            let op = b[q];
            q += 1;
            let n = cs.n;
            match op {
                34 => {
                    if n >= 7 {
                        let (dx1, dy1, dx2, dx3, dx4, dx5, dy5) = (
                            cs.s[n - 7], cs.s[n - 6], cs.s[n - 5], cs.s[n - 4], cs.s[n - 3], cs.s[n - 2], cs.s[n - 1],
                        );
                        let x0 = cs.x;
                        let y0 = cs.y;
                        let x1 = x0 + dx1;
                        cub(x0, y0, x1, y0 + dy1, x0 + dx2, y0, x0 + dx2 + dx3, y0, k);
                        let x2 = x0 + dx2 + dx3;
                        cub(x2, y0, x2 + dx4, y0, x2 + dx4, y0 + dy5, x2 + dx4 + dx5, y0 + dy5, k);
                        cs.x = x2 + dx4 + dx5;
                        cs.y = y0 + dy5;
                    }
                    cs.n = 0;
                }
                35 => {
                    if n >= 13 {
                        let mut x0 = cs.x;
                        let mut y0 = cs.y;
                        let mut i = 0;
                        while i < 2 {
                            let o2 = n - 13 + i * 6;
                            let x1 = x0 + cs.s[o2];
                            let y1 = y0 + cs.s[o2 + 1];
                            let x2 = x1 + cs.s[o2 + 2];
                            let y2 = y1 + cs.s[o2 + 3];
                            let x3 = x2 + cs.s[o2 + 4];
                            let y3 = y2 + cs.s[o2 + 5];
                            cub(x0, y0, x1, y1, x2, y2, x3, y3, k);
                            x0 = x3;
                            y0 = y3;
                            i += 1;
                        }
                        cs.x = x0;
                        cs.y = y0;
                    }
                    cs.n = 0;
                }
                36 => {
                    if n >= 9 {
                        let x0 = cs.x;
                        let y0 = cs.y;
                        let x1 = x0 + cs.s[n - 9];
                        let y1 = y0 + cs.s[n - 8];
                        let x2 = x1 + cs.s[n - 7];
                        let x3 = x2 + cs.s[n - 6];
                        cub(x0, y0, x1, y1, x2, y1, x3, y1, k);
                        let y3 = y1 + cs.s[n - 5];
                        let x4 = x3 + cs.s[n - 4];
                        let y4 = y3 + cs.s[n - 3];
                        let x5 = x4 + cs.s[n - 2];
                        let y5 = y4 + cs.s[n - 1];
                        cub(x3, y1, x4, y3, x4, y4, x5, y5, k);
                        cs.x = x5;
                        cs.y = y5;
                    }
                    cs.n = 0;
                }
                37 => {
                    if n >= 11 {
                        let mut x0 = cs.x;
                        let mut y0 = cs.y;
                        let mut dx = 0.0f32;
                        let mut dy = 0.0f32;
                        let mut i = 0;
                        while i < 6 {
                            dx += cs.s[n - 11 + i * 2];
                            dy += cs.s[n - 10 + i * 2];
                            i += 1;
                        }
                        let d6 = cs.s[n - 1];
                        let mut a = 0;
                        while a < 2 {
                            let o2 = n - 11 + a * 6;
                            let x1 = x0 + if a == 0 { cs.s[o2] } else { cs.s[o2] };
                            let y1 = y0 + if a == 0 { cs.s[o2 + 1] } else { cs.s[o2 + 1] };
                            let x2 = x1 + cs.s[o2 + 2];
                            let y2 = y1 + if a == 0 { 0.0 } else { cs.s[o2 + 3] };
                            let y2b = y2;
                            let x3 = x2 + if a == 0 { cs.s[o2 + 4] } else { 0.0 };
                            let y3 = y2b + if a == 0 { 0.0 } else { cs.s[o2 + 5] };
                            cub(x0, y0, x1, y1, x2, y2b, x3, y3, k);
                            x0 = x3;
                            y0 = y3;
                            a += 1;
                        }
                        if (dx.abs()) > (dy.abs()) {
                            cs.x = x0 + d6;
                        } else {
                            cs.y = y0 + d6;
                        }
                        cs.y = if (dx.abs()) > (dy.abs()) { y0 } else { y0 + d6 };
                    }
                    cs.n = 0;
                }
                _ => {
                    cs.n = 0;
                }
            }
        } else {
            let n = cs.n;
            match v {
                1 | 3 | 18 | 23 => {
                    cs.stems += (n / 2) as i32;
                    cs.n = 0;
                }
                19 | 20 => {
                    if n > 0 {
                        cs.stems += (n / 2) as i32;
                    }
                    cs.n = 0;
                    q += ((cs.stems + 7) / 8) as usize;
                }
                21 => {
                    let mut a = n;
                    if a > 2 && !width {
                        width = true;
                        a -= 1;
                    }
                    if a >= 2 {
                        mark();
                        cs.x += cs.s[a - 2];
                        cs.y += cs.s[a - 1];
                        add_pt(((cs.x * k as f32) as i32) >> 16, -(((cs.y * k as f32) as i32) >> 16));
                        cs.n = 0;
                    }
                }
                22 => {
                    let mut a = n;
                    if a > 1 && !width {
                        width = true;
                        a -= 1;
                    }
                    if a >= 1 {
                        mark();
                        cs.x += cs.s[a - 1];
                        add_pt(((cs.x * k as f32) as i32) >> 16, -(((cs.y * k as f32) as i32) >> 16));
                    }
                    cs.n = 0;
                }
                4 => {
                    let mut a = n;
                    if a > 1 && !width {
                        width = true;
                        a -= 1;
                    }
                    if a >= 1 {
                        mark();
                        cs.y += cs.s[a - 1];
                        add_pt(((cs.x * k as f32) as i32) >> 16, -(((cs.y * k as f32) as i32) >> 16));
                    }
                    cs.n = 0;
                }
                5 => {
                    let mut i = 0;
                    while i + 1 < n {
                        cs.x += cs.s[i];
                        cs.y += cs.s[i + 1];
                        add_f(cs.x, cs.y, k);
                        i += 2;
                    }
                    cs.n = 0;
                }
                6 | 7 => {
                    let mut i = 0;
                    let mut horiz = v == 6;
                    while i < n {
                        if horiz {
                            cs.x += cs.s[i];
                        } else {
                            cs.y += cs.s[i];
                        }
                        add_f(cs.x, cs.y, k);
                        horiz = !horiz;
                        i += 1;
                    }
                    cs.n = 0;
                }
                8 => {
                    let mut i = 0;
                    while i + 5 < n {
                        let x1 = cs.x + cs.s[i];
                        let y1 = cs.y + cs.s[i + 1];
                        let x2 = x1 + cs.s[i + 2];
                        let y2 = y1 + cs.s[i + 3];
                        let x3 = x2 + cs.s[i + 4];
                        let y3 = y2 + cs.s[i + 5];
                        cub(cs.x, cs.y, x1, y1, x2, y2, x3, y3, k);
                        cs.x = x3;
                        cs.y = y3;
                        i += 6;
                    }
                    cs.n = 0;
                }
                24 => {
                    let mut i = 0;
                    while i + 7 < n {
                        let x1 = cs.x + cs.s[i];
                        let y1 = cs.y + cs.s[i + 1];
                        let x2 = x1 + cs.s[i + 2];
                        let y2 = y1 + cs.s[i + 3];
                        let x3 = x2 + cs.s[i + 4];
                        let y3 = y2 + cs.s[i + 5];
                        cub(cs.x, cs.y, x1, y1, x2, y2, x3, y3, k);
                        cs.x = x3;
                        cs.y = y3;
                        i += 6;
                    }
                    if i + 1 < n {
                        cs.x += cs.s[i];
                        cs.y += cs.s[i + 1];
                        add_f(cs.x, cs.y, k);
                    }
                    cs.n = 0;
                }
                25 => {
                    let mut i = 0;
                    while i + 5 < n - 1 {
                        cs.x += cs.s[i];
                        cs.y += cs.s[i + 1];
                        add_f(cs.x, cs.y, k);
                        i += 2;
                    }
                    if i + 5 < n {
                        let x1 = cs.x + cs.s[i];
                        let y1 = cs.y + cs.s[i + 1];
                        let x2 = x1 + cs.s[i + 2];
                        let y2 = y1 + cs.s[i + 3];
                        let x3 = x2 + cs.s[i + 4];
                        let y3 = y2 + cs.s[i + 5];
                        cub(cs.x, cs.y, x1, y1, x2, y2, x3, y3, k);
                        cs.x = x3;
                        cs.y = y3;
                    }
                    cs.n = 0;
                }
                26 | 27 => {
                    let mut i = 0;
                    let mut extra = 0.0f32;
                    if n % 4 == 1 {
                        extra = cs.s[0];
                        i = 1;
                    }
                    while i + 3 < n {
                        let c1 = cs.s[i];
                        let c2 = cs.s[i + 1];
                        let c3 = cs.s[i + 2];
                        let c4 = cs.s[i + 3] + if i + 4 == n { extra } else { 0.0 };
                        let (x1, y1, x2, y2, x3, y3);
                        if v == 26 {
                            x1 = cs.x;
                            y1 = cs.y + c1;
                            x2 = x1 + c2;
                            y2 = y1 + c3;
                            x3 = x2;
                            y3 = y2 + c4;
                        } else {
                            let c1x = if i == 0 || n % 4 == 1 && i == 1 { 0.0 } else { 0.0 };
                            let _ = c1x;
                            x1 = cs.x + c1;
                            y1 = cs.y;
                            x2 = x1 + c2;
                            y2 = y1 + c3;
                            x3 = x2 + c4;
                            y3 = y2;
                        }
                        cub(cs.x, cs.y, x1, y1, x2, y2, x3, y3, k);
                        cs.x = x3;
                        cs.y = y3;
                        i += 4;
                    }
                    cs.n = 0;
                }
                30 | 31 => {
                    let mut i = 0;
                    let mut horiz = v == 31;
                    while i + 3 < n {
                        let mut c1 = cs.s[i];
                        let mut c2 = cs.s[i + 1];
                        let mut c3 = cs.s[i + 2];
                        let mut c4 = cs.s[i + 3];
                        if i + 5 == n {
                            if horiz {
                                c4 = cs.s[i + 4];
                            } else {
                                c1 = cs.s[i + 4];
                            }
                        }
                        let (x1, y1, x2, y2, x3, y3);
                        if horiz {
                            x1 = cs.x + c1;
                            y1 = cs.y;
                            x2 = x1 + c2;
                            y2 = y1 + c3;
                            x3 = x2;
                            y3 = y2 + c4;
                        } else {
                            x1 = cs.x;
                            y1 = cs.y + c1;
                            x2 = x1 + c2;
                            y2 = y1 + c3;
                            x3 = x2 + c4;
                            y3 = y2;
                        }
                        cub(cs.x, cs.y, x1, y1, x2, y2, x3, y3, k);
                        cs.x = x3;
                        cs.y = y3;
                        horiz = !horiz;
                        i += 4;
                    }
                    cs.n = 0;
                }
                10 => {
                    let idxn = (cs.s[n - 1] as i32 + bias(lsubn)) as usize;
                    cs.n -= 1;
                    if idxn < lsubn {
                        let (a, l) = idxi(b, lsub, idxn);
                        cff_run(cs, a, l, k, lsub, lsubn, gsub, gsubn, depth + 1);
                    }
                }
                29 => {
                    let idxn = (cs.s[n - 1] as i32 + bias(gsubn)) as usize;
                    cs.n -= 1;
                    if idxn < gsubn {
                        let (a, l) = idxi(b, gsub, idxn);
                        cff_run(cs, a, l, k, lsub, lsubn, gsub, gsubn, depth + 1);
                    }
                }
                11 | 14 => {
                    return;
                }
                _ => {
                    cs.n = 0;
                }
            }
        }
    }
}

fn load_cff(gid: usize, k: i32) {
    let t = tab();
    let b = d();
    let (a, l) = idxi(b, t.cs, gid);
    if l == 0 {
        return;
    }
    let (lsub, lsubn, _, _) = cff_local(gid);
    let mut cs = Cs { x: 0.0, y: 0.0, s: [0.0; 48], n: 0, stems: 0 };
    cff_run(&mut cs, a, l, k, lsub, lsubn, t.gsub, t.gsubn, 0);
}

fn load_glyph(g: usize, k: i32, dx: i32, dy: i32, depth: u8) {
    if depth > 4 {
        return;
    }
    unsafe {
    if NP > 800 {
        return;
    }
    let b = d();
    let (o, e) = glyph_range(g);
    if e <= o || o + 10 > b.len() {
        return;
    }
    let nc = b16(b, o);
    if nc >= 0 {
        if nc > 0 && nc <= 64 {
            simple(o, nc as usize, k, dx, dy);
        }
    } else {
        let mut q = o + 10;
        loop {
            if q + 4 > b.len() {
                return;
            }
            let fl = b16(b, q) as u16;
            let cg = b16(b, q + 2) as usize;
            q += 4;
            let (mut a1, mut a2) = (0i32, 0i32);
            if fl & 1 != 0 {
                a1 = b16s(b, q);
                a2 = b16s(b, q + 2);
                q += 4;
            } else {
                a1 = b[q] as i8 as i32;
                a2 = b[q + 1] as i8 as i32;
                q += 2;
            }
            let (tx, ty) = if fl & 2 != 0 { (a1, a2) } else { (0, 0) };
            if fl & 8 != 0 {
                q += 2;
            } else if fl & 0x40 != 0 {
                q += 4;
            } else if fl & 0x80 != 0 {
                q += 8;
            }
            load_glyph(cg, k, dx + tx, dy + ty, depth + 1);
            if fl & 0x20 == 0 {
                return;
            }
        }
    }
    }
}

pub fn text_width(t: &str, px: i32) -> i32 {
    if !ready() {
        return 0;
    }
    let mut w = 0;
    for ch in t.chars() {
        w += match gi(ch) {
            Some(g) => adv(g, px),
            None => px / 2,
        };
    }
    w
}

pub fn draw_in(font: usize, g: &Screen, x: i32, y: i32, t: &str, px: i32, c: u32) {
    use_font(font);
    draw(g, x, y, t, px, c);
}

pub fn width_in(font: usize, t: &str, px: i32) -> i32 {
    use_font(font);
    text_width(t, px)
}

pub fn draw(g: &Screen, x: i32, y: i32, t: &str, px: i32, c: u32) {
    if !ready() {
        return;
    }
    let mut cx = x;
    for ch in t.chars() {
        if let Some(gg) = gi(ch) {
            draw_glyph(g, gg as usize, cx, y, px, c);
            cx += adv(gg, px);
        } else {
            cx += px / 2;
        }
    }
}

pub fn draw_glyph(g: &Screen, gi: usize, x: i32, y: i32, px: i32, c: u32) {
    let t = tab();
    let k = (px << 16) / t.upm.max(1);
    unsafe {
        NP = 0;
        NC = 0;
        if t.glyf != 0 {
            load_glyph(gi, k, 0, 0, 0);
        } else {
            load_cff(gi, k);
        }
        let n = NP;
        if n < 3 {
            return;
        }
        let ox = x * 16;
        let oy = y * 16;
        let mut j = -px;
        while j < px / 4 + 4 {
            let mut i = 0;
            while i < px + 4 {
                CV[i as usize] = 0;
                i += 1;
            }
            let mut sy = 0;
            while sy < 4 {
                let yy = j * 16 + sy * 4 + 2 + oy;
                let mut nc = 0;
                let mut c = 0;
                let nn = if NC == 0 { 1 } else { NC };
                while c < nn {
                    let s0 = if NC == 0 { 0 } else { CB[c] as usize };
                    let e0 = if NC == 0 { n } else if c + 1 < NC { CB[c + 1] as usize } else { n };
                    let mut i = s0;
                    while i < e0 {
                        let nb = if i + 1 == e0 { s0 } else { i + 1 };
                        let (x0, y0) = (PTX[i] * 16 + ox, PTY[i] * 16 + oy);
                        let (x1, y1) = (PTX[nb] * 16 + ox, PTY[nb] * 16 + oy);
                        if (y0 <= yy) != (y1 <= yy) && y1 != y0 {
                            let xx = x0 + (yy - y0) * (x1 - x0) / (y1 - y0);
                            if nc < 1390 {
                                CX[nc] = xx;
                                nc += 1;
                            }
                        }
                        i += 1;
                    }
                    c += 1;
                }
                let mut p = 0;
                while p < nc {
                    let mut q = p + 1;
                    while q < nc {
                        if CX[q] < CX[p] {
                            CX.swap(p, q);
                        }
                        q += 1;
                    }
                    p += 1;
                }
                let mut p = 0;
                while p + 1 < nc {
                    let s = CX[p] / 16 - x;
                    let e = CX[p + 1] / 16 - x;
                    let mut u = s;
                    while u <= e {
                        if u >= 0 && u < px + 4 {
                            CV[u as usize] += 1;
                        }
                        u += 1;
                    }
                    p += 2;
                }
                sy += 1;
            }
            let mut i = 0;
            while i < px + 4 {
                let a = CV[i as usize] as u32;
                if a > 0 {
                    let al = if a > 4 { 4 } else { a };
                    g.mix(x + i, y + j, c, al * 63);
                }
                i += 1;
            }
            j += 1;
        }
    }
}
