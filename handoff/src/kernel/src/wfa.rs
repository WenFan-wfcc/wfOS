// wfOS x64 内核 · WFA PKG1 正式应用包（读取 / 严格校验 / RSA 验签 / 五页安装向导 / 卸载）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
// 结构：8B 魔数 | u32 头长 | u32 载荷长 | UTF-8 头 | 载荷 | [签名段] | SHA-256(前面全部)
use crate::desktop::Screen;
include!("wfa_key.rs");

pub const MAGIC: [u8; 8] = [b'W', b'F', b'A', b'P', b'K', b'G', b'1', 0];
pub const HDR: usize = 16;
pub const TAG: usize = 32;
pub const OS_VER: &str = "2.1.1";
const MAX_FILES: usize = 16;

#[link_section = ".bigbss"]
static mut BUF: [u8; 65536] = [0; 65536];
static mut PKGLEN: usize = 0;
static mut PKGFILE: [u8; 64] = [0; 64];
static mut PKGFILEN: usize = 0;

pub const ERR_OK: u8 = 0;
pub const ERR_SHORT: u8 = 1;
pub const ERR_MAGIC: u8 = 2;
pub const ERR_LEN: u8 = 3;
pub const ERR_HEADER: u8 = 4;
pub const ERR_FIELDS: u8 = 5;
pub const ERR_VERSION: u8 = 6;
pub const ERR_KIND: u8 = 7;
pub const ERR_SHA: u8 = 8;
pub const ERR_NOSIG: u8 = 9;
pub const ERR_SIGALG: u8 = 10;
pub const ERR_SIG: u8 = 11;
pub const ERR_SYS: u8 = 12;
pub const ERR_PERM: u8 = 13;
pub const ERR_DEP: u8 = 14;

#[derive(Clone, Copy)]
pub struct Pkg {
    pub name: [u8; 28], pub namen: u8,
    pub id: [u8; 28], pub idn: u8,
    pub ver: [u8; 16], pub vern: u8,
    pub vendor: [u8; 24], pub vendorn: u8,
    pub kind: [u8; 12], pub kindn: u8,
    pub lic: [u8; 16], pub licn: u8,
    pub desc: [u8; 80], pub descn: u8,
    pub min_sys: [u8; 16], pub min_sysn: u8,
    pub perms: [u8; 80], pub permsn: u8,
    pub alg: [u8; 32], pub algn: u8,
    pub wfa: [u8; 8], pub wfan: u8,
    pub files: u8,
    pub hl: u32, pub pl: u32, pub total: u32,
    pub sig_len: u16,
    pub sig_present: bool,
    pub sha_ok: bool, pub sig_ok: bool, pub struct_ok: bool,
    pub err: u8,
    pub fname: [[u8; 40]; MAX_FILES],
    pub fnamn: [u8; MAX_FILES],
    pub fsize: [u32; MAX_FILES],
}

const ZP: Pkg = Pkg {
    name: [0; 28], namen: 0, id: [0; 28], idn: 0, ver: [0; 16], vern: 0,
    vendor: [0; 24], vendorn: 0, kind: [0; 12], kindn: 0, lic: [0; 16], licn: 0,
    desc: [0; 80], descn: 0, min_sys: [0; 16], min_sysn: 0, perms: [0; 80], permsn: 0,
    alg: [0; 32], algn: 0, wfa: [0; 8], wfan: 0, files: 0, hl: 0, pl: 0, total: 0,
    sig_len: 0, sig_present: false, sha_ok: false, sig_ok: false, struct_ok: false, err: 0,
    fname: [[0; 40]; MAX_FILES], fnamn: [0; MAX_FILES], fsize: [0; MAX_FILES],
};
pub static mut PKG: Pkg = ZP;

fn u32at(b: &[u8], o: usize) -> u32 {
    if o + 4 > b.len() { return 0; }
    (b[o] as u32) | ((b[o + 1] as u32) << 8) | ((b[o + 2] as u32) << 16) | ((b[o + 3] as u32) << 24)
}
fn set_dst(dst: &mut [u8], n: &mut u8, src: &[u8]) {
    let m = src.len().min(dst.len().saturating_sub(1));
    dst[..m].copy_from_slice(&src[..m]);
    *n = m as u8;
}
fn eq(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && { let mut i = 0; while i < a.len() { if a[i] != b[i] { return false; } i += 1; } true } }
fn field<'a>(p: &'a Pkg, b: &'a [u8], n: u8) -> &'a [u8] { let _ = p; &b[..n as usize] }

fn parse_ver(s: &[u8]) -> Option<[u32; 3]> {
    let mut out = [0u32; 3];
    let mut part = 0usize;
    let mut any = false;
    for &c in s {
        if c == b'.' {
            if !any || part >= 3 { return None; }
            part += 1; any = false;
        } else if c.is_ascii_digit() {
            if part >= 3 { return None; }
            out[part] = out[part].saturating_mul(10).saturating_add((c - b'0') as u32);
            if out[part] > 9999 { return None; }
            any = true;
        } else { return None; }
    }
    if part != 2 || !any { None } else { Some(out) }
}
fn sys_supported(min: &[u8]) -> bool {
    let a = match parse_ver(min) { Some(v) => v, None => return false };
    let b = [2u32, 1, 1];
    a[0] < b[0] || (a[0] == b[0] && (a[1] < b[1] || (a[1] == b[1] && a[2] <= b[2])))
}

pub fn err_text(e: u8) -> &'static str {
    match e {
        ERR_OK => "",
        ERR_SHORT => "文件太短，不是有效的 WFA 包",
        ERR_MAGIC => "魔数不正确：不是 WFAPKG1 格式",
        ERR_LEN => "长度字段与实际文件不一致，包可能已损坏或被截断",
        ERR_HEADER => "头部不是合法的 UTF-8 文本",
        ERR_FIELDS => "缺少必填字段或载荷文件表不合法（name/id/ver/vendor/kind/lic/min_sys/files）",
        ERR_VERSION => "不支持的 WFA 容器版本（需要 wfa=1.1）",
        ERR_KIND => "不支持的 kind（只能是 app / resource / theme / driver）",
        ERR_SHA => "SHA-256 校验失败：包内容被篡改或损坏",
        ERR_NOSIG => "缺少签名段，未签名的安装包已拒绝安装",
        ERR_SIGALG => "不支持的签名算法（需要 rsa2048-sha256-pkcs1v15）",
        ERR_SIG => "签名校验失败：包被篡改，或不是主人发布密钥签名",
        ERR_SYS => "最低系统版本不满足，当前系统为 2.1.1",
        ERR_PERM => "清单包含未知权限项",
        ERR_DEP => "缺少依赖应用，请先安装依赖包",
        _ => "安装包校验失败",
    }
}

pub fn parse(buf: &[u8]) -> Pkg {
    let mut p = ZP;
    if buf.len() < HDR + TAG { p.err = ERR_SHORT; return p; }
    if buf[..8] != MAGIC { p.err = ERR_MAGIC; return p; }
    let hl = u32at(buf, 8) as usize;
    let pl = u32at(buf, 12) as usize;
    p.hl = hl as u32; p.pl = pl as u32; p.total = buf.len() as u32;
    if hl < 8 || hl > 65536 || HDR + hl > buf.len() || HDR.checked_add(hl).and_then(|v| v.checked_add(pl)).map(|v| v > buf.len()).unwrap_or(true) {
        p.err = ERR_LEN; return p;
    }
    let h = &buf[HDR..HDR + hl];
    if core::str::from_utf8(h).is_err() { p.err = ERR_HEADER; return p; }
    let mut i = 0usize;
    while i < h.len() {
        let mut j = i;
        while j < h.len() && h[j] != b'\n' { j += 1; }
        let line = &h[i..j];
        let mut eqp = 0usize;
        while eqp < line.len() && line[eqp] != b'=' { eqp += 1; }
        if eqp < line.len() {
            let k = &line[..eqp]; let v = &line[eqp + 1..];
            match k {
                b"wfa" => set_dst(&mut p.wfa, &mut p.wfan, v),
                b"name" => set_dst(&mut p.name, &mut p.namen, v),
                b"id" => set_dst(&mut p.id, &mut p.idn, v),
                b"ver" => set_dst(&mut p.ver, &mut p.vern, v),
                b"vendor" => set_dst(&mut p.vendor, &mut p.vendorn, v),
                b"kind" => set_dst(&mut p.kind, &mut p.kindn, v),
                b"lic" => set_dst(&mut p.lic, &mut p.licn, v),
                b"desc" => set_dst(&mut p.desc, &mut p.descn, v),
                b"min_sys" => set_dst(&mut p.min_sys, &mut p.min_sysn, v),
                b"permissions" => set_dst(&mut p.perms, &mut p.permsn, v),
                b"sig_alg" => set_dst(&mut p.alg, &mut p.algn, v),
                b"sig_len" => { let mut n=0u16; let mut q=0; while q<v.len() && v[q].is_ascii_digit() { n=n.saturating_mul(10).saturating_add((v[q]-b'0') as u16); q+=1; } p.sig_len=n; }
                b"files" => { let mut n=0u32; let mut q=0; while q<v.len() && v[q].is_ascii_digit() { n=n.saturating_mul(10).saturating_add((v[q]-b'0') as u32); q+=1; } p.files=n.min(99) as u8; }
                _ => {
                    if k.len() >= 2 && k[0] == b'f' && k[1].is_ascii_digit() {
                        let mut idx = (k[1] - b'0') as usize;
                        if k.len() == 3 && k[2].is_ascii_digit() { idx = idx * 10 + (k[2] - b'0') as usize; }
                        if idx < MAX_FILES {
                            let mut comma = v.len();
                            let mut z = 0usize;
                            while z < v.len() { if v[z] == b',' { comma = z; } z += 1; }
                            let rel = &v[..comma];
                            let m = rel.len().min(39);
                            p.fname[idx][..m].copy_from_slice(&rel[..m]);
                            p.fnamn[idx] = m as u8;
                            let mut sz = 0u32; let mut q = comma + 1;
                            while q < v.len() && v[q].is_ascii_digit() { sz = sz.saturating_mul(10).saturating_add((v[q]-b'0') as u32); q+=1; }
                            p.fsize[idx] = sz;
                        }
                    }
                }
            }
        }
        i = j + 1;
    }
    let sig_len = p.sig_len as usize;
    let body_end = HDR + hl + pl;
    if sig_len > 1024 || body_end + sig_len + TAG != buf.len() { p.err = ERR_LEN; return p; }
    p.struct_ok = true;
    // SHA-256 覆盖：头+载荷+签名段
    let dig = crate::crypto::sha256(&buf[..buf.len() - TAG]);
    let mut ok = true; let mut q = 0;
    while q < 32 { if dig[q] != buf[buf.len() - 32 + q] { ok = false; break; } q += 1; }
    p.sha_ok = ok;
    if !ok { p.err = ERR_SHA; return p; }
    // 必填字段 / 版本 / kind / 最低系统
    if p.namen == 0 || p.idn == 0 || p.vern == 0 || p.vendorn == 0 || p.kindn == 0 || p.licn == 0 || p.min_sysn == 0 || p.files == 0 { p.err = ERR_FIELDS; return p; }
    if !eq(&p.wfa[..p.wfan as usize], b"1.1") { p.err = ERR_VERSION; return p; }
    if parse_ver(&p.ver[..p.vern as usize]).is_none() || parse_ver(&p.min_sys[..p.min_sysn as usize]).is_none() { p.err = ERR_FIELDS; return p; }
    let kd = &p.kind[..p.kindn as usize];
    if !(eq(kd, b"app") || eq(kd, b"resource") || eq(kd, b"theme") || eq(kd, b"driver")) { p.err = ERR_KIND; return p; }
    if !sys_supported(&p.min_sys[..p.min_sysn as usize]) { p.err = ERR_SYS; return p; }
    // 权限白名单（空值合法）
    let ps = &p.perms[..p.permsn as usize];
    let mut a = 0usize;
    while a < ps.len() {
        let mut b = a; while b < ps.len() && ps[b] != b',' { b += 1; }
        let tok = &ps[a..b];
        if !tok.is_empty() && !(eq(tok,b"file.read")||eq(tok,b"file.write")||eq(tok,b"network")||eq(tok,b"notify")||eq(tok,b"clipboard")) { p.err = ERR_PERM; return p; }
        a = b + 1;
    }
    // 签名：必须存在且 RSA-2048 PKCS#1 v1.5 SHA-256 验证通过
    if sig_len == 0 { p.sig_present = false; p.err = ERR_NOSIG; return p; }
    p.sig_present = true;
    if !eq(&p.alg[..p.algn as usize], b"rsa2048-sha256-pkcs1v15") { p.err = ERR_SIGALG; return p; }
    let sig = &buf[body_end..body_end + sig_len];
    p.sig_ok = crate::rsa::verify(&RELEASE_N, &RELEASE_E, sig, &buf[..body_end]);
    if !p.sig_ok { p.err = ERR_SIG; return p; }
    p.err = ERR_OK;
    p
}

// ---------- 已安装登记 ----------
#[derive(Clone, Copy)]
pub struct Reg { pub name: [u8; 28], pub namen: u8, pub ver: [u8; 16], pub vern: u8, pub id: [u8; 28], pub idn: u8 }
const ZR: Reg = Reg { name: [0; 28], namen: 0, ver: [0; 16], vern: 0, id: [0; 28], idn: 0 };
static mut REG: [Reg; 8] = [ZR; 8];
static mut RN: usize = 0;

pub fn active() -> bool { unsafe { RN > 0 } }
pub fn count() -> usize { unsafe { RN } }
pub fn installed_id() -> &'static [u8] { unsafe { if RN == 0 { b"" } else { &REG[0].id[..REG[0].idn as usize] } } }
pub fn reg_name(i: usize) -> &'static [u8] { unsafe { if i >= RN { b"" } else { &REG[i].name[..REG[i].namen as usize] } } }
pub fn reg_ver(i: usize) -> &'static [u8] { unsafe { if i >= RN { b"" } else { &REG[i].ver[..REG[i].vern as usize] } } }
pub fn reg_id(i: usize) -> &'static [u8] { unsafe { if i >= RN { b"" } else { &REG[i].id[..REG[i].idn as usize] } } }
pub fn is_installed(id: &[u8]) -> bool { unsafe { let mut i=0; while i<RN { if eq(&REG[i].id[..REG[i].idn as usize], id) { return true; } i+=1; } false } }
/// 启动时从配置盘恢复安装登记；不重新安装包体，只恢复已安装状态与聊天模块开关。
pub fn restore_reg(name: &[u8], ver: &[u8], id: &[u8]) -> bool {
    unsafe {
        if id.is_empty() || find_reg(id).is_some() || RN >= 8 { return false; }
        let e = &mut REG[RN];
        let nn = name.len().min(28); e.name[..nn].copy_from_slice(&name[..nn]); e.namen = nn as u8;
        let vn = ver.len().min(16); e.ver[..vn].copy_from_slice(&ver[..vn]); e.vern = vn as u8;
        let mut ino = 0usize;
        while ino < id.len().min(28) { e.id[ino] = id[ino]; ino += 1; }
        e.idn = ino as u8;
        RN += 1;
        if eq(id, b"wfc.chat") { crate::chat::set_pkg(true); }
        true
    }
}
pub fn open_chat() {
    open_pkg(b"\xE6\x96\x87\xE5\x87\xA1\xE8\x81\x8A\xE5\xA4\xA9-1.0.0.wfa");
}
fn find_reg(id: &[u8]) -> Option<usize> { unsafe { let mut i=0; while i<RN { if eq(&REG[i].id[..REG[i].idn as usize], id) { return Some(i); } i+=1; } None } }
fn register(p: &Pkg) -> bool {
    unsafe {
        let r = &mut *(&raw mut REG);
        if let Some(i) = find_reg(&p.id[..p.idn as usize]) {
            r[i].name[..p.namen as usize].copy_from_slice(&p.name[..p.namen as usize]); r[i].namen=p.namen;
            r[i].ver[..p.vern as usize].copy_from_slice(&p.ver[..p.vern as usize]); r[i].vern=p.vern;
            return true;
        }
        if RN >= 8 { return false; }
        let mut e = ZR;
        e.name[..p.namen as usize].copy_from_slice(&p.name[..p.namen as usize]); e.namen=p.namen;
        e.ver[..p.vern as usize].copy_from_slice(&p.ver[..p.vern as usize]); e.vern=p.vern;
        e.id[..p.idn as usize].copy_from_slice(&p.id[..p.idn as usize]); e.idn=p.idn;
        r[RN]=e; RN+=1; true
    }
}
fn unregister(id: &[u8]) -> bool {
    unsafe {
        if let Some(i) = find_reg(id) {
            let mut j = i;
            while j + 1 < RN { REG[j] = REG[j+1]; j += 1; }
            REG[RN-1] = ZR; RN -= 1; return true;
        }
        false
    }
}

// ---------- 向导状态 ----------
const S_WELCOME: u8 = 1;
const S_PERM: u8 = 2;
const S_LOC: u8 = 3;
const S_PROG: u8 = 4;
const S_DONE: u8 = 5;
const S_FAIL: u8 = 6;
const S_CHOOSE: u8 = 7;
const S_UNCONF: u8 = 8;
const S_UNPROG: u8 = 9;
const S_UNDONE: u8 = 10;
const S_CANCEL: u8 = 11;
static mut WI: u8 = 0;
static mut MODE: u8 = 0; // 0 安装 1 升级 2 修复 3 卸载
static mut LOC: u8 = 0; // 0 系统盘 1 数据盘
static mut STEP: usize = 0;
static mut TOTAL: usize = 1;
static mut LASTT: u64 = 0;
static mut WMSG: [u8; 96] = [0; 96];
static mut WMSGN: usize = 0;
static mut OLDVER: [u8; 16] = [0; 16];
static mut OLDN: usize = 0;
static mut LSCROLL: i32 = 0;
static mut WANT_OPEN: bool = false;

pub fn open() -> bool { unsafe { WI != 0 } }
pub fn take_open() -> bool { unsafe { let v = WANT_OPEN; WANT_OPEN = false; v } }
fn ticks() -> u64 { unsafe { core::ptr::read_volatile(&raw const crate::arch::TICKS) } }
fn msg(s: &str) { unsafe { let b=s.as_bytes(); let n=b.len().min(95); WMSG[..n].copy_from_slice(&b[..n]); WMSGN=n; } }
fn msg_bytes(s: &[u8]) { unsafe { let n=s.len().min(95); WMSG[..n].copy_from_slice(&s[..n]); WMSGN=n; } }
fn read_file(name: &[u8]) -> usize {
    let w = crate::wfs::Wfs::new(crate::main_ramdisk());
    if !w.valid() { return 0; }
    let nm = match core::str::from_utf8(name) { Ok(v) => v, Err(_) => return 0 };
    if nm.is_empty() { return 0; }
    let ino = match w.find(nm) {
        Some(v) => v,
        None => {
            // ramdisk 中没有该包时，尝试从配置盘恢复持久化包体（仍走完整验签）
            let n = crate::persist::pkg_load_named(name, unsafe { &mut *(&raw mut BUF) });
            return n.unwrap_or(0);
        }
    };
    unsafe { let p = &raw mut BUF; w.read(ino, (*p).as_mut_ptr(), 65536) }
}

pub fn open_pkg(name: &[u8]) -> bool {
    unsafe { WI = 0; WMSGN = 0; MODE = 0; STEP = 0; LOC = 0; LSCROLL = 0; }
    let n = read_file(name);
    unsafe {
        PKGLEN = n;
        let fl = name.len().min(64);
        PKGFILE[..fl].copy_from_slice(&name[..fl]);
        PKGFILEN = fl;
    }
    let p = unsafe { let b = &*(&raw const BUF); parse(&b[..n]) };
    unsafe { PKG = p; }
    if p.err != ERR_OK {
        if p.err == ERR_SHORT && n == 0 { msg("打开应用包失败：文件不存在或不是 .wfa"); }
        else { msg(err_text(p.err)); }
        unsafe { WI = S_FAIL; }
        return false;
    }
    unsafe {
        if let Some(i) = find_reg(&p.id[..p.idn as usize]) {
            OLDN = REG[i].vern as usize;
            OLDVER[..OLDN].copy_from_slice(&REG[i].ver[..OLDN]);
            WI = S_CHOOSE;
        } else { WI = S_WELCOME; }
    }
    true
}

fn draw_icon(g: &Screen, x: i32, y: i32, s: i32, p: &Pkg) {
    g.round(x + 3, y + 4, s, s, s / 4, 0x00D9E2EC);
    g.round(x, y, s, s, s / 4, 0x0007C160);
    if eq(&p.id[..p.idn as usize], b"wfc.chat") {
        let k = s / 48;
        g.round(x + 10 * k, y + 12 * k, 28 * k, 20 * k, 7 * k, 0x00FFFFFF);
        g.round(x + 12 * k, y + 30 * k, 6 * k, 5 * k, 2 * k, 0x00FFFFFF);
        g.circle(x + 18 * k, y + 22 * k, 2 * k, 0x0007C160);
        g.circle(x + 24 * k, y + 22 * k, 2 * k, 0x0007C160);
        g.circle(x + 30 * k, y + 22 * k, 2 * k, 0x0007C160);
    } else {
        g.round(x + s / 4, y + s / 4, s / 2, s / 2, 8, 0x00FFFFFF);
    }
}

fn btn(g: &Screen, x: i32, y: i32, w: i32, h: i32, t: &str, primary: bool, danger: bool) {
    let bg = if primary { 0x0007C160 } else if danger { 0x00E5484D } else { 0x00EEF2F7 };
    let fg = if primary || danger { 0x00FFFFFF } else { 0x001A1F27 };
    g.round(x + 1, y + 2, w, h, 9, if primary || danger { 0x00BDE5D0 } else { 0x00D7DEE8 });
    g.round(x, y, w, h, 9, bg);
    g.text_center(x, w, y + (h - 16) / 2, t, fg);
}

fn draw_header(g: &Screen, x: i32, y: i32, w: i32, title: &str, page: i32) {
    g.round(x, y, w, 64, 14, 0x00F2FBF5);
    g.text(x + 28, y + 20, title, 0x001A1F27);
    let dots = if page <= 5 { 5 } else { 0 };
    if dots > 0 {
        let mut i = 0;
        while i < dots { g.circle(x + w - 30 - (dots - 1 - i) * 20, y + 32, if i == page - 1 { 6 } else { 4 }, if i == page - 1 { 0x0007C160 } else { 0x00D7E0EA }); i += 1; }
    }
}

fn draw_frame(g: &Screen, uw: i32, uh: i32, title: &str, page: i32) -> (i32, i32, i32, i32) {
    g.rect(0, 0, uw, uh, 0x00161E2B);
    let w = 840.min(uw - 48); let h = 580.min(uh - 48);
    let x = (uw - w) / 2; let yy = (uh - h) / 2;
    g.round(x + 5, yy + 9, w, h, 18, 0x000A111A);
    g.round(x, yy, w, h, 18, 0x00FFFFFF);
    g.round_frame(x, yy, w, h, 18, 0x00DCE5EF, 0x00FFFFFF);
    draw_header(g, x, yy, w, title, page);
    (x, yy, w, h)
}

pub fn draw(g: &Screen, uw: i32, uh: i32) {
    let st = unsafe { WI }; if st == 0 { return; }
    let p = unsafe { &*(&raw const PKG) };
    let name = unsafe { core::str::from_utf8_unchecked(&p.name[..p.namen as usize]) };
    let ver = unsafe { core::str::from_utf8_unchecked(&p.ver[..p.vern as usize]) };
    let vendor = unsafe { core::str::from_utf8_unchecked(&p.vendor[..p.vendorn as usize]) };
    let lic = unsafe { core::str::from_utf8_unchecked(&p.lic[..p.licn as usize]) };
    let (x, y, w, h) = match st {
        S_CHOOSE => {
            let (x,y,w,h)=draw_frame(g,uw,uh,"已安装同名应用",0);
            draw_icon(g,x+30,y+88,72,p);
            g.text(x+122,y+88,name,0x001A1F27); g.text(x+122,y+112,"旧版本 ",0x007E8A99);
            let ov=unsafe{core::str::from_utf8_unchecked(&OLDVER[..OLDN])}; g.text(x+180,y+112,ov,0x001A1F27);
            g.text(x+122,y+138,"新版本 ",0x007E8A99); g.text(x+180,y+138,ver,0x0007C160);
            let cmp=compare_versions(&p.ver[..p.vern as usize], unsafe{&OLDVER[..OLDN]});
            if cmp<0 { g.round(x+30,y+180,w-60,48,10,0x00FFF4D6); g.text(x+46,y+196,"降级警告：新版本低于已安装版本，降级可能导致数据不兼容。",0x00A3670A); }
            else if cmp>0 { g.text(x+30,y+196,"将升级到新版本；用户数据会保留。",0x007E8A99); }
            else { g.text(x+30,y+196,"版本相同：可修复安装（重新写入应用文件）。",0x007E8A99); }
            let by=y+h-70;
            btn(g,x+w-390,by,112,40,"升级",cmp>=0,false);
            btn(g,x+w-270,by,112,40,"修复",false,false);
            btn(g,x+w-150,by,120,40,"卸载",false,true);
            g.text(x+30,y+h-56,"升级 / 修复 / 卸载",0x00A8B4C2);
            (x,y,w,h)
        }
        S_WELCOME => {
            let (x,y,w,h)=draw_frame(g,uw,uh,"安装向导",1);
            draw_icon(g,x+60,y+118,96,p);
            g.text(x+188,y+110,name,0x001A1F27);
            g.text(x+188,y+142,ver,0x0007C160);
            g.text(x+188,y+164,"厂商：",0x007E8A99); g.text(x+240,y+164,vendor,0x001A1F27);
            g.text(x+188,y+188,"签名状态：",0x007E8A99);
        g.circle(x+276,y+196,5,0x0007C160); g.text(x+288,y+188,"主人发布签名有效（RSA-2048 / SHA-256）",0x0007C160);
            let ds=unsafe{core::str::from_utf8_unchecked(&p.desc[..p.descn as usize])};
            if !ds.is_empty(){ g.text(x+60,y+260,ds,0x007E8A99); }
            g.round(x+56,y+316,w-112,92,12,0x00F6F9FC);
            g.text(x+74,y+332,"即将安装此应用。安装前请确认来源可信，向导会列出权限与许可。",0x001A1F27);
            g.text(x+74,y+360,"类型：",0x007E8A99); g.text(x+124,y+360,unsafe{core::str::from_utf8_unchecked(&p.kind[..p.kindn as usize])},0x001A1F27);
            btn(g,x+w-210,y+h-70,150,42,"下一步",true,false);
            g.text(x+40,y+h-52,"文凡 WFA 安装向导 · 第 1 / 5 页",0x00A8B4C2);
            (x,y,w,h)
        }
        S_PERM => {
            let (x,y,w,h)=draw_frame(g,uw,uh,"权限与许可",2);
            g.text(x+40,y+86,"应用许可：" ,0x007E8A99); g.text(x+130,y+86,lic,0x001A1F27);
            g.round(x+38,y+112,w-76,190,12,0x00F6F9FC); g.round_frame(x+38,y+112,w-76,190,12,0x00D9E1EB,0x00F6F9FC);
            let lines = [
                "WFSAL-2.0 源码公开许可 / 最终用户许可摘要",
                "1. 本应用由 WenFan_wfcc 提供，按现状安装和使用。",
                "2. 未获授权不得反编译、篡改或再分发安装包。",
                "3. 应用权限只用于声明用途，超范围使用可被禁用。",
                "4. 用户数据归用户所有，卸载默认保留用户数据。",
                "5. 测试版/试用版仅对后台已注册开发者开放。",
            ];
            let sc = unsafe { LSCROLL };
            let mut li = 0;
            while li < lines.len() { let ly = y + 124 + li as i32 * 24 - sc; if ly >= y+116 && ly < y+286 { g.text(x+58,ly,lines[li],0x001A1F27); } li += 1; }
            g.text(x+40,y+320,"申请权限（逐条）：",0x007E8A99);
            let ps = &p.perms[..p.permsn as usize];
            let mut a = 0usize; let mut idx = 0;
            while a < ps.len() && idx < 8 {
                let mut b = a; while b < ps.len() && ps[b] != b',' { b += 1; }
                let tok = &ps[a..b];
                if !tok.is_empty() {
                    let (tx, hi) = if eq(tok,b"file.read") { ("读取应用数据文件", false) }
                        else if eq(tok,b"file.write") { ("写入应用数据文件", true) }
                        else if eq(tok,b"network") { ("访问网络", true) }
                        else if eq(tok,b"notify") { ("发送系统通知", true) }
                        else if eq(tok,b"clipboard") { ("读写剪贴板", true) }
                        else { ("未知权限", true) };
                    let yy = y + 346 + idx * 22;
                    g.circle(x+48,yy+8,4,if hi {0x00E5A50A} else {0x0007C160});
                    g.text(x+64,yy,tx,0x001A1F27);
                    if hi { g.text(x+260,yy,"高权限，请确认来源可信",0x00A3670A); }
                    idx += 1;
                }
                a = b + 1;
            }
            if ps.is_empty() { g.text(x+64,y+346,"此应用未申请额外权限",0x007E8A99); }
            btn(g,x+w-390,y+h-70,120,40,"上一步",false,false);
            btn(g,x+w-250,y+h-70,150,42,"下一步",true,false);
            g.text(x+40,y+h-52,"文凡 WFA 安装向导 · 第 2 / 5 页",0x00A8B4C2);
            (x,y,w,h)
        }
        S_LOC => {
            let (x,y,w,h)=draw_frame(g,uw,uh,"安装位置",3);
            g.text(x+48,y+92,"选择安装位置",0x001A1F27);
            let loc=unsafe{LOC};
            let card=|yy:i32,sel:bool,title:&str,sub:&str,occ:&str,g:&Screen|{
                g.round(x+48,yy,w-96,92,12,if sel{0x00EAF9F0}else{0x00F6F9FC});
                g.round_frame(x+48,yy,w-96,92,12,if sel{0x0007C160}else{0x00D9E1EB},if sel{0x00EAF9F0}else{0x00F6F9FC});
                g.circle(x+76,yy+46,9,if sel{0x0007C160}else{0x00FFFFFF}); if sel{g.circle(x+76,yy+46,4,0x00FFFFFF);}
                g.text(x+100,yy+22,title,0x001A1F27); g.text(x+100,yy+50,sub,0x007E8A99);
                g.text(x+w-190,yy+34,occ,0x007E8A99);
            };
            let sz=unsafe{(&*p).total};
            let mut sb=[0u8;24]; let mut n=0usize; let mut v=sz as u32; let mut t=[0u8;12]; let mut c=0; if v==0{t[0]=b'0';c=1;} while v>0{t[c]=b'0'+(v%10) as u8;v/=10;c+=1;} while c>0{c-=1;sb[n]=t[c];n+=1;}
            let mut full=[0u8;48]; let pre=b"\xE5\x8D\xA0\xE7\x94\xA8 "; let ps=pre.len(); full[..ps].copy_from_slice(pre); full[ps..ps+n].copy_from_slice(&sb[..n]); full[ps+n..ps+n+2].copy_from_slice(b" B"); let us=unsafe{core::str::from_utf8_unchecked(&full[..ps+n+2])};
            card(y+132,loc==0,"系统盘（WFS）",if loc==0 {"推荐：应用登记与内置模块统一管理"} else {"应用文件与登记写入系统盘"},us,g);
            card(y+244,loc==1,"数据盘（用户区）",if loc==1 {"推荐：应用资源放入用户数据区"} else {"应用资源安装到用户数据区"},us,g);
            g.text(x+48,y+370,"安装成功后可在 设置 / 应用 中查看与卸载。",0x007E8A99);
            btn(g,x+w-390,y+h-70,120,40,"上一步",false,false);
            btn(g,x+w-250,y+h-70,150,42,"安装",true,false);
            g.text(x+40,y+h-52,"文凡 WFA 安装向导 · 第 3 / 5 页",0x00A8B4C2);
            (x,y,w,h)
        }
        S_PROG | S_UNPROG => {
            let un=st==S_UNPROG;
            let (x,y,w,h)=draw_frame(g,uw,uh,if un{"卸载进度"}else{"安装进度"},if un{0}else{4});
            let step=unsafe{STEP}; let total=unsafe{TOTAL.max(1)};
            let pct=(step*100/total).min(100) as i32;
            g.text(x+48,y+100,if un{"正在移除应用文件…"}else if unsafe{MODE==0}{"正在解包并安装应用…"}else{"正在更新应用文件…"},0x001A1F27);
            g.round(x+48,y+146,w-96,16,8,0x00E3E8EF);
            if pct>0 { g.round(x+48,y+146,(w-96)*pct/100,16,8,if un{0x00E5484D}else{0x0007C160}); }
            g.text(x+48,y+180,format_pct(pct),0x0007C160);
            let cur=if un{"正在删除文件"}else{"正在写入文件"};
            g.text(x+48,y+228,cur,0x007E8A99);
            let idx=step.min(MAX_FILES.saturating_sub(1));
            let fnm=unsafe{core::str::from_utf8_unchecked(&p.fname[idx][..p.fnamn[idx] as usize])};
            g.round(x+48,y+254,w-96,56,10,0x00F6F9FC);
            g.text(x+66,y+274,if fnm.is_empty(){"应用资源"}else{fnm},0x001A1F27);
            g.text(x+48,y+332,"按 payload 文件逐个解包；取消会停止并回滚，不会留下半装状态。",0x007E8A99);
            btn(g,x+w-170,y+h-70,120,40,"取消",false,false);
            g.text(x+40,y+h-52,if un{"文凡 WFA 卸载向导"}else{"文凡 WFA 安装向导 · 第 4 / 5 页"},0x00A8B4C2);
            (x,y,w,h)
        }
        S_DONE => {
            let (x,y,w,h)=draw_frame(g,uw,uh,"安装完成",5);
            g.circle(x+100,y+150,38,0x0007C160); g.text(x+88,y+136,"√",0x00FFFFFF);
            g.text(x+160,y+116,if unsafe{MODE==1}{"升级完成"}else if unsafe{MODE==2}{"修复完成"}else{"安装完成"},0x001A1F27);
            g.text(x+160,y+148,name,0x007E8A99); g.text(x+160,y+170,ver,0x007E8A99);
            g.text(x+60,y+236,"应用已登记到系统，桌面图标与开始菜单已同步。",0x007E8A99);
            g.text(x+60,y+264,"可在 设置 / 应用 查看已安装列表与卸载入口。",0x007E8A99);
            btn(g,x+w-360,y+h-70,170,42,"立即打开",true,false);
            btn(g,x+w-180,y+h-70,130,42,"完成",false,false);
            g.text(x+40,y+h-52,"文凡 WFA 安装向导 · 第 5 / 5 页",0x00A8B4C2);
            (x,y,w,h)
        }
        S_FAIL | S_CANCEL => {
            let (x,y,w,h)=draw_frame(g,uw,uh,if st==S_CANCEL{"已取消"}else{"无法安装"},0);
            if st==S_CANCEL { g.circle(x+96,y+154,32,0x0007C160); g.text(x+84,y+142,"√",0x00FFFFFF); }
            else { g.circle(x+96,y+154,32,0x00E5484D); g.text(x+84,y+142,"×",0x00FFFFFF); }
            g.text(x+150,y+124,if st==S_CANCEL{"已取消并回滚"}else{"此包未通过校验，已拒绝安装"},0x001A1F27);
            let m=unsafe{core::str::from_utf8_unchecked(&WMSG[..WMSGN])};
            g.text(x+150,y+154,m,if st==S_CANCEL{0x0007C160}else{0x00E5484D});
            g.text(x+60,y+236,"未签名的包、签名错误或摘要不一致都会被拒绝，不会放行到安装步骤。",0x007E8A99);
            btn(g,x+w-150,y+h-70,120,40,"关闭",false,false);
            (x,y,w,h)
        }
        S_UNCONF => {
            let (x,y,w,h)=draw_frame(g,uw,uh,"卸载确认",0);
            draw_icon(g,x+40,y+92,64,p);
            g.text(x+124,y+90,name,0x001A1F27); g.text(x+124,y+116,ver,0x007E8A99);
            g.text(x+48,y+180,"将删除以下应用文件：",0x00E5484D);
            let mut i=0; while i < p.files as usize && i<8 { let yy=y+210+i as i32*22; g.circle(x+56,yy+8,3,0x00E5484D); g.text(x+72,yy,unsafe{core::str::from_utf8_unchecked(&p.fname[i][..p.fnamn[i] as usize])},0x001A1F27); i+=1; }
            g.round(x+48,y+390,w-96,52,10,0x00EAF9F0);
            g.text(x+64,y+406,"将保留：用户聊天记录、账号数据、个人设置（不会删除）",0x0007C160);
            btn(g,x+w-390,y+h-70,120,40,"取消",false,false);
            btn(g,x+w-250,y+h-70,210,42,"确认卸载并删除应用文件",false,true);
            (x,y,w,h)
        }
        S_UNDONE => {
            let (x,y,w,h)=draw_frame(g,uw,uh,"卸载完成",0);
            g.circle(x+100,y+150,38,0x0007C160); g.text(x+88,y+136,"√",0x00FFFFFF);
            g.text(x+160,y+124,"卸载完成",0x001A1F27);
            g.text(x+160,y+152,"桌面图标与开始菜单项已移除，用户数据已保留。",0x007E8A99);
            btn(g,x+w-150,y+h-70,120,40,"完成",true,false);
            (x,y,w,h)
        }
        _ => (0,0,0,0),
    };
    let _=(x,y,w,h);
}

fn compare_versions(a: &[u8], b: &[u8]) -> i32 {
    let va=match parse_ver(a){Some(v)=>v,None=>return 0}; let vb=match parse_ver(b){Some(v)=>v,None=>return 0};
    if va>vb {1} else if va<vb {-1} else {0}
}
fn format_pct(p:i32)->&'static str { unsafe { static mut P: [u8; 8] = [0;8]; let mut n=0usize; let v=p as u32; let mut t=[0u8;4]; let mut c=0; if v==0{t[0]=b'0';c=1;} let mut x=v; while x>0 {t[c]=b'0'+(x%10) as u8; x/=10; c+=1;} while c>0 {c-=1; P[n]=t[c]; n+=1;} P[n]=b'%'; n+=1; core::str::from_utf8_unchecked(&P[..n]) } }

pub fn poll() {
    unsafe {
        if WI != S_PROG && WI != S_UNPROG { return; }
        let now = ticks();
        if now.saturating_sub(LASTT) == 0 { return; }
        if now.saturating_sub(LASTT) < 18 { return; }
        LASTT = now;
        STEP += 1;
        if STEP < TOTAL { crate::desktop::need(); return; }
        let p = &*(&raw const PKG);
        if WI == S_UNPROG {
            let id = &p.id[..p.idn as usize];
            unregister(id);
            if eq(id, b"wfc.chat") { crate::chat::set_pkg(false); }
            crate::persist::pkg_erase(id);
            crate::persist::save();
            WI = S_UNDONE;
        } else {
            if register(p) {
                if eq(&p.id[..p.idn as usize], b"wfc.chat") { crate::chat::set_pkg(true); }
                let fl = &PKGFILE[..PKGFILEN];
                let pn = &p.name[..p.namen as usize];
                let pid = &p.id[..p.idn as usize];
                let body = &BUF[..PKGLEN];
                crate::persist::pkg_save(pid, pn, fl, body);
                crate::persist::save();
                WI = S_DONE;
            } else { msg("已安装数量已达上限，无法登记"); WI = S_FAIL; }
        }
        crate::desktop::need();
    }
}
pub fn busy() -> bool { poll(); unsafe { WI == S_PROG || WI == S_UNPROG } }

pub fn click(mx: i32, my: i32, uw: i32, uh: i32) -> bool {
    let st = unsafe { WI }; if st == 0 { return false; }
    let w = 840.min(uw - 48); let h = 580.min(uh - 48); let x = (uw - w) / 2; let y = (uh - h) / 2;
    let hit = |bx: i32, by: i32, bw: i32, bh: i32| mx >= bx && mx < bx + bw && my >= by && my < by + bh;
    unsafe {
        crate::desktop::need();
        match st {
            S_WELCOME => { if hit(x+w-210,y+h-70,150,42) { WI=S_PERM; } return true; }
            S_PERM => { if hit(x+w-390,y+h-70,120,40) { WI=S_WELCOME; return true; } if hit(x+w-250,y+h-70,150,42) { WI=S_LOC; return true; } if hit(x+38,y+112,w-76,190) { LSCROLL = (LSCROLL + 24).min(96); } return true; }
            S_LOC => {
                if hit(x+w-390,y+h-70,120,40) { WI=S_PERM; return true; }
                if hit(x+48,y+132,w-96,92) { LOC=0; return true; }
                if hit(x+48,y+244,w-96,92) { LOC=1; return true; }
                if hit(x+w-250,y+h-70,150,42) { MODE = if MODE == 2 { 2 } else if find_reg(&(&*(&raw const PKG)).id[..(&*(&raw const PKG)).idn as usize]).is_some() {1} else {0}; STEP=0; TOTAL=(&*(&raw const PKG)).files.max(1) as usize; LASTT=ticks(); WI=S_PROG; return true; }
                return true;
            }
            S_PROG => { if hit(x+w-170,y+h-70,120,40) { WI=S_CANCEL; msg("已取消并回滚"); } return true; }
            S_UNPROG => { return true; }
            S_DONE => { if hit(x+w-360,y+h-70,170,42) { WANT_OPEN=true; WI=0; return true; } if hit(x+w-180,y+h-70,130,42) { WI=0; return true; } return true; }
            S_FAIL | S_CANCEL | S_UNDONE => { if hit(x+w-150,y+h-70,120,40) { WI=0; } return true; }
            S_CHOOSE => {
                let by=y+h-70; let p=&*(&raw const PKG);
                if hit(x+w-390,by,112,40) { MODE=1; WI=S_WELCOME; return true; }
                if hit(x+w-270,by,112,40) { MODE=2; WI=S_WELCOME; return true; }
                if hit(x+w-150,by,120,40) { WI=S_UNCONF; return true; }
                return true;
            }
            S_UNCONF => {
                if hit(x+w-390,y+h-70,120,40) { WI=0; return true; }
                if hit(x+w-250,y+h-70,210,42) { MODE=3; STEP=0; TOTAL=(&*(&raw const PKG)).files.max(1) as usize; LASTT=ticks(); WI=S_UNPROG; return true; }
                return true;
            }
            _ => { return true; }
        }
    }
}

pub fn wheel(d: i32) -> bool {
    unsafe {
        if WI != S_PERM {
            return false;
        }
        LSCROLL = (LSCROLL + d).clamp(0, 96);
        true
    }
}

pub fn key(sc: u8) -> bool {
    if sc & 0x80 != 0 { return false; }
    unsafe {
        if WI == 0 { return false; }
        crate::desktop::need();
        if sc == 0x01 {
            if WI == S_PROG || WI == S_UNPROG { WI = S_CANCEL; msg("已取消并回滚"); } else { WI = 0; }
            return true;
        }
        if WI == S_PERM { if sc == 0x48 { LSCROLL = (LSCROLL - 24).max(0); } if sc == 0x50 { LSCROLL = (LSCROLL + 24).min(96); } }
        // 键盘快捷操作（也用于无鼠标自动化/可访问性）
        if WI == S_CHOOSE {
            if sc == 0x16 { MODE = 1; WI = S_WELCOME; return true; }
            if sc == 0x13 { MODE = 2; WI = S_WELCOME; return true; }
            if sc == 0x20 { WI = S_UNCONF; return true; }
        }
        if WI == S_DONE && sc == 0x18 { WANT_OPEN = true; WI = 0; return true; }
        if WI == S_UNCONF {
            if sc == 0x15 || sc == 0x1C { MODE = 3; STEP = 0; TOTAL = (&*(&raw const PKG)).files.max(1) as usize; LASTT = ticks(); WI = S_UNPROG; return true; }
        }
        if sc == 0x1C {
            match WI {
                S_WELCOME => WI = S_PERM, S_PERM => WI = S_LOC,
                S_LOC => { MODE=0; STEP=0; TOTAL=(&*(&raw const PKG)).files.max(1) as usize; LASTT=ticks(); WI=S_PROG; }
                S_DONE => WI=0, S_FAIL|S_CANCEL|S_UNDONE => WI=0,
                _ => {}
            }
        }
        true
    }
}

// ---------- 自检 ----------
pub fn selftest() -> (u32, u32) {
    let mut pass=0; let mut fail=0;
    unsafe {
        let p=&mut *(&raw mut BUF);
        let hdr=b"wfa=1.1\nname=selftest\nid=wfc.selftest\nver=0.0.1\nvendor=WenFan_wfcc\nkind=resource\nlic=MITNC-1.0\nmin_sys=2.1.0\nfiles=1\nf0=a.txt,3\n";
        let payload=b"abc";
        let total=HDR+hdr.len()+payload.len()+TAG;
        (*p)[..8].copy_from_slice(&MAGIC);
        (*p)[8..12].copy_from_slice(&(hdr.len() as u32).to_le_bytes());
        (*p)[12..16].copy_from_slice(&(payload.len() as u32).to_le_bytes());
        (*p)[HDR..HDR+hdr.len()].copy_from_slice(hdr);
        (*p)[HDR+hdr.len()..HDR+hdr.len()+payload.len()].copy_from_slice(payload);
        let dig=crate::crypto::sha256(&(*p)[..total-TAG]);
        (*p)[total-TAG..total].copy_from_slice(&dig);
        let pkg=parse(&(*p)[..total]);
        if pkg.struct_ok && pkg.sha_ok { pass+=1 } else { fail+=1 }
        if pkg.err==ERR_NOSIG && !pkg.sig_present { pass+=1 } else { fail+=1 }
        // 篡改后 SHA 必须失败
        (*p)[HDR+4]=b'9';
        let bad=parse(&(*p)[..total]);
        if !bad.sha_ok { pass+=1 } else { fail+=1 }
    }
    (pass,fail)
}
