// wfOS x64 内核 · WFA 原生应用包（读取 / 校验 / 安装 / 安装向导）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
// 包结构：8 字节魔数 | u32 头长 | u32 载荷长 | 头(UTF-8 行文本) | 载荷 | SHA-256(前面全部)
use crate::desktop::Screen;

pub const MAGIC: [u8; 8] = [b'W', b'F', b'A', b'P', b'K', b'G', b'1', 0];
pub const HDR: usize = 16;
pub const TAG: usize = 32;

#[link_section = ".bigbss"]
static mut BUF: [u8; 32768] = [0; 32768];

#[derive(Clone, Copy)]
pub struct Pkg {
    pub name: [u8; 28],
    pub namen: u8,
    pub id: [u8; 28],
    pub idn: u8,
    pub ver: [u8; 16],
    pub vern: u8,
    pub vendor: [u8; 24],
    pub vendorn: u8,
    pub kind: [u8; 12],
    pub kindn: u8,
    pub lic: [u8; 16],
    pub licn: u8,
    pub files: u8,
    pub hl: u32,
    pub pl: u32,
    pub total: u32,
    pub sha_ok: bool,
    pub struct_ok: bool,
}

const ZP: Pkg = Pkg {
    name: [0; 28],
    namen: 0,
    id: [0; 28],
    idn: 0,
    ver: [0; 16],
    vern: 0,
    vendor: [0; 24],
    vendorn: 0,
    kind: [0; 12],
    kindn: 0,
    lic: [0; 16],
    licn: 0,
    files: 0,
    hl: 0,
    pl: 0,
    total: 0,
    sha_ok: false,
    struct_ok: false,
};

pub static mut PKG: Pkg = ZP;

fn u32at(b: &[u8], o: usize) -> u32 {
    if o + 4 > b.len() {
        return 0;
    }
    (b[o] as u32) | ((b[o + 1] as u32) << 8) | ((b[o + 2] as u32) << 16) | ((b[o + 3] as u32) << 24)
}

fn set_dst(dst: &mut [u8], n: &mut u8, src: &[u8]) {
    let m = src.len().min(dst.len().saturating_sub(1));
    dst[..m].copy_from_slice(&src[..m]);
    *n = m as u8;
}

pub fn parse(buf: &[u8]) -> Pkg {
    let mut p = ZP;
    if buf.len() < HDR + TAG {
        return p;
    }
    if buf[..8] != MAGIC {
        return p;
    }
    let hl = u32at(buf, 8) as usize;
    let pl = u32at(buf, 12) as usize;
    p.hl = hl as u32;
    p.pl = pl as u32;
    p.total = buf.len() as u32;
    if HDR + hl + pl + TAG != buf.len() {
        return p;
    }
    p.struct_ok = true;
    // 头字段
    let h = &buf[HDR..HDR + hl];
    let mut i = 0;
    while i < h.len() {
        let mut j = i;
        while j < h.len() && h[j] != b'\n' {
            j += 1;
        }
        let line = &h[i..j];
        let mut eq = 0;
        while eq < line.len() && line[eq] != b'=' {
            eq += 1;
        }
        if eq < line.len() {
            let k = &line[..eq];
            let v = &line[eq + 1..];
            match k {
                b"name" => set_dst(&mut p.name, &mut p.namen, v),
                b"id" => set_dst(&mut p.id, &mut p.idn, v),
                b"ver" => set_dst(&mut p.ver, &mut p.vern, v),
                b"vendor" => set_dst(&mut p.vendor, &mut p.vendorn, v),
                b"kind" => set_dst(&mut p.kind, &mut p.kindn, v),
                b"lic" => set_dst(&mut p.lic, &mut p.licn, v),
                b"files" => {
                    let mut n = 0u32;
                    let mut q = 0;
                    while q < v.len() && v[q].is_ascii_digit() {
                        n = n * 10 + (v[q] - b'0') as u32;
                        q += 1;
                    }
                    p.files = n.min(99) as u8;
                }
                _ => {}
            }
        }
        i = j + 1;
    }
    // SHA-256 全包校验
    let body = &buf[..buf.len() - TAG];
    let dig = crate::crypto::sha256(body);
    let mut ok = true;
    let mut i = 0;
    while i < 32 {
        if dig[i] != buf[buf.len() - 32 + i] {
            ok = false;
            break;
        }
        i += 1;
    }
    p.sha_ok = ok;
    p
}

// ---------- 已安装登记 ----------
#[derive(Clone, Copy)]
pub struct Reg {
    pub name: [u8; 28],
    pub namen: u8,
    pub ver: [u8; 16],
    pub vern: u8,
    pub id: [u8; 28],
    pub idn: u8,
}

const ZR: Reg = Reg { name: [0; 28], namen: 0, ver: [0; 16], vern: 0, id: [0; 28], idn: 0 };

static mut REG: [Reg; 4] = [ZR; 4];
static mut RN: usize = 0;
static mut ON: bool = false;

pub fn active() -> bool {
    unsafe { RN > 0 }
}

pub fn installed_id() -> &'static [u8] {
    unsafe {
        if RN == 0 {
            return b"";
        }
        let r = &*(&raw const REG);
        &r[0].id[..r[0].idn as usize]
    }
}

pub fn reg_name(i: usize) -> &'static [u8] {
    unsafe {
        let r = &*(&raw const REG);
        if i >= RN {
            return b"";
        }
        &r[i].name[..r[i].namen as usize]
    }
}

pub fn reg_ver(i: usize) -> &'static [u8] {
    unsafe {
        let r = &*(&raw const REG);
        if i >= RN {
            return b"";
        }
        &r[i].ver[..r[i].vern as usize]
    }
}

pub fn count() -> usize {
    unsafe { RN }
}

fn register(p: &Pkg) -> bool {
    unsafe {
        let r = &mut *(&raw mut REG);
        // 同一个 id 已装 → 更新
        let mut i = 0;
        while i < RN {
            if &r[i].id[..r[i].idn as usize] == &p.id[..p.idn as usize] && p.idn > 0 {
                r[i].ver[..p.vern as usize].copy_from_slice(&p.ver[..p.vern as usize]);
                r[i].vern = p.vern;
                return true;
            }
            i += 1;
        }
        if RN >= 4 {
            return false;
        }
        let mut e = ZR;
        e.name[..p.namen as usize].copy_from_slice(&p.name[..p.namen as usize]);
        e.namen = p.namen;
        e.ver[..p.vern as usize].copy_from_slice(&p.ver[..p.vern as usize]);
        e.vern = p.vern;
        e.id[..p.idn as usize].copy_from_slice(&p.id[..p.idn as usize]);
        e.idn = p.idn;
        r[RN] = e;
        RN += 1;
        true
    }
}

// ---------- 安装向导状态 ----------
static mut WI: u8 = 0; // 0 关 1 向导 2 安装中 3 完成 4 失败
static mut WT0: u64 = 0;
static mut WMSG: [u8; 48] = [0; 48];
static mut WMSGN: usize = 0;

pub fn open() -> bool {
    unsafe { WI != 0 }
}

fn ticks() -> u64 {
    unsafe { core::ptr::read_volatile(&raw const crate::arch::TICKS) }
}

fn msg(s: &[u8]) {
    unsafe {
        let n = s.len().min(47);
        WMSG[..n].copy_from_slice(&s[..n]);
        WMSGN = n;
    }
}

fn read_file(name: &[u8]) -> usize {
    let w = crate::wfs::Wfs::new(crate::main_ramdisk());
    if !w.valid() {
        return 0;
    }
    let nm = core::str::from_utf8(name).unwrap_or("");
    if nm.is_empty() {
        return 0;
    }
    let ino = match w.find(nm) {
        Some(v) => v,
        None => return 0,
    };
    unsafe {
        let p = &raw mut BUF;
        w.read(ino, (*p).as_mut_ptr(), 32768)
    }
}

pub fn open_pkg(name: &[u8]) -> bool {
    unsafe {
        WI = 0;
        WMSGN = 0;
    }
    let n = read_file(name);
    if n < HDR + TAG {
        msg(b"\xE6\x89\x93\xE5\xBC\x80\xE5\x8C\x85\xE5\xA4\xB1\xE8\xB4\xA5");
        unsafe { WI = 4 };
        return false;
    }
    let p = unsafe {
        let b = &*(&raw const BUF);
        parse(&b[..n])
    };
    unsafe {
        PKG = p;
    }
    if !p.struct_ok {
        msg(b"\xE7\xBB\x93\xE6\x9E\x84\xE9\x94\x99\xE8\xAF\xAF");
        unsafe { WI = 4 };
        return false;
    }
    if !p.sha_ok {
        msg(b"SHA-256 \xE4\xB8\x8D\xE5\x8C\xB9\xE9\x85\x8D");
        unsafe { WI = 4 };
        return false;
    }
    unsafe { WI = 1 };
    true
}

pub fn draw(g: &Screen, uw: i32, uh: i32) {
    let st = unsafe { WI };
    if st == 0 {
        return;
    }
    // 遮罩
    let mut y = 0;
    while y < uh {
        g.hline(0, y, uw, 0x00121A24);
        y += 2;
    }
    let w = 660.min(uw - 40);
    let h = 420.min(uh - 60);
    let x = (uw - w) / 2;
    let y = (uh - h) / 2;
    g.round(x + 4, y + 8, w, h, 16, 0x000A111A);
    g.round(x, y, w, h, 14, 0x00FFFFFF);
    let p = unsafe { &*(&raw const PKG) };
    let name = unsafe { core::str::from_utf8_unchecked(&p.name[..p.namen as usize]) };
    // 顶栏
    g.text(x + 24, y + 20, "WFA 应用包安装", 0x001A1F27);
    let kw = g.text_width("WFA 1.0");
    g.round(x + w - 24 - kw - 16, y + 16, kw + 16, 24, 6, 0x00E8F5EC);
    g.text(x + w - 24 - kw - 8, y + 20, "WFA 1.0", 0x0007C160);
    g.hline(x + 20, y + 50, w - 40, 0x00E3E8EF);
    // 包图标
    g.round(x + 24, y + 64, 64, 64, 12, 0x0007C160);
    g.round(x + 36, y + 74, 40, 26, 9, 0x00FFFFFF);
    g.rect(x + 40, y + 100, 9, 7, 0x00FFFFFF);
    g.circle(x + 47, y + 86, 3, 0x0007C160);
    g.circle(x + 56, y + 86, 3, 0x0007C160);
    g.circle(x + 65, y + 86, 3, 0x0007C160);
    // 名称 / 版本
    if name.is_empty() {
        g.text(x + 100, y + 68, "未知应用包", 0x001A1F27);
    } else {
        g.text(x + 100, y + 68, name, 0x001A1F27);
    }
    let ver = unsafe { core::str::from_utf8_unchecked(&p.ver[..p.vern as usize]) };
    g.text(x + 100, y + 90, ver, 0x007E8A99);
    let vendor = unsafe { core::str::from_utf8_unchecked(&p.vendor[..p.vendorn as usize]) };
    g.text(x + 100, y + 108, vendor, 0x007E8A99);
    // 明细
    let mut ry = y + 150;
    let rows: [[&str; 2]; 4] = [
        ["包标识", "id"],
        ["类型", "kind"],
        ["文件数", "files"],
        ["许可", "lic"],
    ];
    let mut i = 0;
    while i < 4 {
        g.text(x + 24, ry, rows[i][0], 0x007E8A99);
        let v: &[u8] = match i {
            0 => &p.id[..p.idn as usize],
            1 => &p.kind[..p.kindn as usize],
            2 => {
                static mut FB: [u8; 8] = [0; 8];
                let mut v2 = unsafe { &mut *(&raw mut FB) };
                let mut n = 0usize;
                let mut num = p.files as u32;
                if num == 0 {
                    v2[0] = b'0';
                    n = 1;
                }
                let mut tmp = [0u8; 8];
                let mut c = 0;
                while num > 0 {
                    tmp[c] = b'0' + (num % 10) as u8;
                    num /= 10;
                    c += 1;
                }
                while c > 0 {
                    c -= 1;
                    v2[n] = tmp[c];
                    n += 1;
                }
                &v2[..n]
            }
            _ => &p.lic[..p.licn as usize],
        };
        g.text(x + 110, ry, unsafe { core::str::from_utf8_unchecked(v) }, 0x001A1F27);
        ry += 24;
        i += 1;
    }
    // 大小与校验
    let mut sb = [0u8; 12];
    let mut n = 0usize;
    let mut kb = (p.total / 1024) as u32;
    if kb == 0 {
        sb[n] = b'0';
        n = 1;
    }
    let mut tmp = [0u8; 12];
    let mut c = 0;
    while kb > 0 {
        tmp[c] = b'0' + (kb % 10) as u8;
        kb /= 10;
        c += 1;
    }
    while c > 0 {
        c -= 1;
        sb[n] = tmp[c];
        n += 1;
    }
    g.text(x + 24, ry, "大小", 0x007E8A99);
    g.text(x + 110, ry, unsafe { core::str::from_utf8_unchecked(&sb[..n]) }, 0x001A1F27);
    g.text(x + 110 + g.text_width(unsafe { core::str::from_utf8_unchecked(&sb[..n]) }) + 6, ry, "KB", 0x007E8A99);
    ry += 30;
    let sha_t = if p.sha_ok { "SHA-256 校验通过" } else { "SHA-256 校验失败" };
    g.circle(x + 32, ry + 8, 7, if p.sha_ok { 0x0007C160 } else { 0x00E5484D });
    if p.sha_ok {
        g.text(x + 26, ry + 4, "√", 0x00FFFFFF);
    } else {
        g.text(x + 26, ry + 4, "×", 0x00FFFFFF);
    }
    g.text(x + 48, ry, sha_t, if p.sha_ok { 0x001A1F27 } else { 0x00E5484D });
    // 状态提示
    let s = unsafe { (st, WMSGN) };
    if s.1 > 0 {
        let m = unsafe { core::str::from_utf8_unchecked(&WMSG[..WMSGN]) };
        g.text(x + 24, y + h - 116, m, 0x00E5484D);
    }
    if st == 2 {
        let d = (ticks().saturating_sub(unsafe { WT0 })) as i32;
        let pw = (w - 48) as i64 * d.min(120) as i64 / 120;
        g.round(x + 24, y + h - 86, w - 48, 10, 5, 0x00E3E8EF);
        if pw > 4 {
            g.round(x + 24, y + h - 86, pw as i32, 10, 5, 0x0007C160);
        }
        g.text(x + 24, y + h - 106, "正在写入应用资源…", 0x007E8A99);
    }
    if st == 3 {
        g.text(x + 24, y + h - 106, "安装完成，应用资源已生效。", 0x0007C160);
    }
    // 按钮
    let by = y + h - 58;
    let btn = |bx: i32, bw: i32, t: &str, bg: u32, fg: u32, g: &Screen| {
        g.round(bx, by, bw, 34, 8, bg);
        g.text_center(bx, bw, by + 9, t, fg);
    };
    if st == 1 {
        btn(x + w - 236, 100, "取消", 0x00F1F4F8, 0x001A1F27, g);
        btn(x + w - 128, 104, "安装", 0x0007C160, 0x00FFFFFF, g);
    } else if st == 3 {
        btn(x + w - 128, 104, "完成", 0x0007C160, 0x00FFFFFF, g);
    } else {
        btn(x + w - 128, 104, "关闭", 0x00F1F4F8, 0x001A1F27, g);
    }
    g.text(x + 24, y + h - 48, "文凡 WFA 包格式 · 由安装器校验 SHA-256 后登记", 0x00A8B4C2);
}

pub fn click(mx: i32, my: i32, uw: i32, uh: i32) -> bool {
    let st = unsafe { WI };
    if st == 0 {
        return false;
    }
    let w = 660.min(uw - 40);
    let h = 420.min(uh - 60);
    let x = (uw - w) / 2;
    let y = (uh - h) / 2;
    let by = y + h - 58;
    let hit = |bx: i32, bw: i32| mx >= bx && mx < bx + bw && my >= by && my < by + 34;
    unsafe {
        crate::desktop::need();
        if st == 1 {
            if hit(x + w - 128, 104) {
                WI = 2;
                WT0 = ticks();
                let p = &*(&raw const PKG);
                crate::chat::set_pkg(p.idn > 0);
                return true;
            }
            if hit(x + w - 236, 100) {
                WI = 0;
                return true;
            }
            return true;
        }
        if st == 3 {
            if hit(x + w - 128, 104) {
                WI = 0;
                return true;
            }
            return true;
        }
        if hit(x + w - 128, 104) {
            WI = 0;
            return true;
        }
        true
    }
}

pub fn poll() {
    unsafe {
        if WI == 2 && ticks().saturating_sub(WT0) >= 120 {
            let p = &*(&raw const PKG);
            let ok = register(p);
            if ok {
                WI = 3;
            } else {
                msg(b"\xE5\xB7\xB2\xE5\xAE\x89\xE8\xA3\x85 4 \xE4\xB8\xAA\xE5\x8C\x85\xEF\xBC\x8C\xE8\xAF\xB7\xE5\x85\x88\xE5\x8D\xB8\xE8\xBD\xBD");
                WI = 4;
            }
        }
    }
}

pub fn busy() -> bool {
    poll();
    unsafe { WI == 2 }
}

pub fn key(sc: u8) -> bool {
    if sc & 0x80 != 0 {
        return false;
    }
    unsafe {
        if WI == 0 {
            return false;
        }
        crate::desktop::need();
        if sc == 0x01 {
            WI = 0;
            return true;
        }
        if sc == 0x1C {
            if WI == 1 {
                WI = 2;
                WT0 = ticks();
                let p = &*(&raw const PKG);
                crate::chat::set_pkg(p.idn > 0);
            } else if WI != 2 {
                WI = 0;
            }
            return true;
        }
        true
    }
}

// ---------- 自检 ----------
pub fn selftest() -> (u32, u32) {
    let mut pass = 0;
    let mut fail = 0;
    unsafe {
        let p = &mut *(&raw mut BUF);
        let hdr = b"wfa=1\nid=wfc.selftest\nname=\xE8\x87\xAA\xE6\xA3\x80\xE5\x8C\x85\nver=0.0.1\nvendor=WenFan_wfcc\nkind=resource\nlic=MITNC-1.0\nfiles=1\n";
        let payload = b"abc";
        let total = HDR + hdr.len() + payload.len() + TAG;
        (*p)[..8].copy_from_slice(&MAGIC);
        (*p)[8..12].copy_from_slice(&(hdr.len() as u32).to_le_bytes());
        (*p)[12..16].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        (*p)[HDR..HDR + hdr.len()].copy_from_slice(hdr);
        (*p)[HDR + hdr.len()..HDR + hdr.len() + payload.len()].copy_from_slice(payload);
        let dig = crate::crypto::sha256(&(*p)[..total - TAG]);
        (*p)[total - TAG..total].copy_from_slice(&dig);
        let pkg = parse(&(*p)[..total]);
        if pkg.struct_ok { pass += 1 } else { fail += 1 }
        if pkg.sha_ok { pass += 1 } else { fail += 1 }
        if &pkg.id[..pkg.idn as usize] == b"wfc.selftest" { pass += 1 } else { fail += 1 }
        if pkg.files == 1 { pass += 1 } else { fail += 1 }
        // 篡改一个字节后必须校验失败
        (*p)[HDR] = b'w';
        (*p)[HDR] = b'w';
        (*p)[HDR + 1] = b'f';
        (*p)[HDR + 2] = b'a';
        (*p)[HDR + 3] = b'=';
        (*p)[HDR + 4] = b'9';
        let bad = parse(&(*p)[..total]);
        if !bad.sha_ok { pass += 1 } else { fail += 1 }
    }
    (pass, fail)
}
