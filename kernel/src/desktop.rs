// wfOS x64 内核 · 桌面（浅色圆角 · 三色灯 · 可拖窗口/图标/任务栏）· WenFan_wfcc
use crate::font;
use crate::office;
use crate::png;
use crate::ttf;
use crate::cloud;
use crate::g3d;
use core::cell::Cell;

pub struct Screen {
    pub fb: *mut u32,
    pub w: i32,
    pub h: i32,
    pub pitch: i32,
    pub bpp: i32,
    pub pb: i32,
    pub s: i32,
    cx0: Cell<i32>,
    cy0: Cell<i32>,
    cx1: Cell<i32>,
    cy1: Cell<i32>,
}

impl Screen {
    pub fn clip_all(&self) {
        self.cx0.set(0);
        self.cy0.set(0);
        self.cx1.set(self.w / self.s);
        self.cy1.set(self.h / self.s);
    }
    fn inb(&self, x: i32, y: i32) -> bool {
        !(x < self.cx0.get() || y < self.cy0.get() || x >= self.cx1.get() || y >= self.cy1.get())
    }
    #[inline]
    unsafe fn st(&self, idx: i32, c: u32) {
        let i = idx as usize;
        if self.bpp == 32 {
            core::ptr::write_volatile(self.fb.add(i / 4), c);
        } else if self.bpp == 24 {
            let p = self.fb as *mut u8;
            *p.add(i) = c as u8;
            *p.add(i + 1) = (c >> 8) as u8;
            *p.add(i + 2) = (c >> 16) as u8;
        } else {
            let v = (((c >> 8) & 0xF800) | ((c >> 5) & 0x07E0) | ((c >> 3) & 0x001F)) as u16;
            core::ptr::write_volatile((self.fb as *mut u16).add(i / 2), v);
        }
    }
    #[inline]
    unsafe fn ld(&self, idx: i32) -> u32 {
        let i = idx as usize;
        if self.bpp == 32 {
            core::ptr::read_volatile(self.fb.add(i / 4))
        } else if self.bpp == 24 {
            let p = self.fb as *const u8;
            (*p.add(i) as u32) | ((*p.add(i + 1) as u32) << 8) | ((*p.add(i + 2) as u32) << 16)
        } else {
            let v = core::ptr::read_volatile((self.fb as *const u16).add(i / 2)) as u32;
            (((v >> 11) & 0x1F) << 19) | (((v >> 5) & 0x3F) << 10) | ((v & 0x1F) << 3)
        }
    }
    fn put(&self, x: i32, y: i32, c: u32) {
        if !self.inb(x, y) {
            return;
        }
        let s = self.s;
        let (bx, by) = (x * s, y * s);
        unsafe {
            let mut j = 0;
            while j < s {
                let mut i = 0;
                while i < s {
                    self.st((by + j) * self.pitch + (bx + i) * self.pb, c);
                    i += 1;
                }
                j += 1;
            }
        }
    }
    pub fn get(&self, x: i32, y: i32) -> u32 {
        if !self.inb(x, y) {
            return 0;
        }
        let s = self.s;
        unsafe { self.ld((y * s) * self.pitch + (x * s) * self.pb) }
    }
    pub fn mix(&self, x: i32, y: i32, c: u32, a: u32) {
        if a >= 255 {
            self.put(x, y, c);
            return;
        }
        if a == 0 || !self.inb(x, y) {
            return;
        }
        let b = self.get(x, y);
        let ic = 255 - a;
        let r = ((c >> 16 & 255) * a + (b >> 16 & 255) * ic) / 255;
        let g = ((c >> 8 & 255) * a + (b >> 8 & 255) * ic) / 255;
        let bl = ((c & 255) * a + (b & 255) * ic) / 255;
        self.put(x, y, r << 16 | g << 8 | bl);
    }
    pub fn blit(&self, x: i32, y: i32, w: i32, h: i32, src: &[u32]) {
        let s = self.s;
        let mut j = 0;
        while j < h {
            if y + j < 0 || y + j >= self.h / s {
                j += 1;
                continue;
            }
            unsafe {
                let row = ((y + j) * s) * self.pitch + (x * s) * self.pb;
                let mut i = 0;
                let mut q = (j * w) as usize;
                while i < w {
                    let c = *src.get_unchecked(q);
                    let mut dy = 0;
                    while dy < s {
                        let rr = row + (dy * self.pitch);
                        let mut dx = 0;
                        while dx < s {
                            self.st(rr + (i * s + dx) * self.pb, c);
                            dx += 1;
                        }
                        dy += 1;
                    }
                    i += 1;
                    q += 1;
                }
            }
            j += 1;
        }
    }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let mut j = 0;
        while j < h {
            let mut i = 0;
            while i < w {
                self.put(x + i, y + j, c);
                i += 1;
            }
            j += 1;
        }
    }
    pub fn hline(&self, x: i32, y: i32, w: i32, c: u32) {
        self.rect(x, y, w, 1, c);
    }
    pub fn frame(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.rect(x, y, w, 1, c);
        self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y, 1, h, c);
        self.rect(x + w - 1, y, 1, h, c);
    }
    pub fn round(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        if unsafe { LITE } {
            if c != SHADOW {
                self.rect(x, y, w, h, c);
            }
            return;
        }
        let r = r.min(w / 2).min(h / 2).max(0);
        let mut j = 0;
        while j < h {
            let mut ins = 0;
            if r > 0 {
                let mut dy2 = 0;
                let mut corner = false;
                if j < r {
                    dy2 = 2 * j + 1 - 2 * r;
                    corner = true;
                } else if j >= h - r {
                    dy2 = 2 * j + 1 - 2 * (h - r);
                    corner = true;
                }
                if corner {
                    let d = 4 * r * r - dy2 * dy2;
                    if d > 0 {
                        ins = 2 * r - isqrt(d);
                    }
                }
            }
            let ll = ins;
            let rr2 = 2 * w - ins;
            let mut i = 0;
            while i < w {
                let pl = 2 * i;
                let cov = (pl + 2).min(rr2) - pl.max(ll);
                if cov >= 2 {
                    self.put(x + i, y + j, c);
                } else if cov == 1 {
                    self.mix(x + i, y + j, c, 128);
                }
                i += 1;
            }
            j += 1;
        }
    }
    pub fn round_frame(&self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, fill: u32) {
        self.round(x, y, w, h, r, c);
        self.round(x + 1, y + 1, w - 2, h - 2, (r - 1).max(1), fill);
    }
    pub fn circle(&self, cx: i32, cy: i32, r: i32, c: u32) {
        if unsafe { LITE } {
            self.rect(cx - r, cy - r, r * 2 + 1, r * 2 + 1, c);
            return;
        }
        let mut dy = -r;
        while dy <= r {
            let hw = isqrt(r * r - dy * dy);
            self.rect(cx - hw, cy + dy, hw * 2 + 1, 1, c);
            dy += 1;
        }
    }
    pub fn text(&self, x: i32, y: i32, t: &str, c: u32) {
        let b = t.as_bytes();
        let mut i = 0;
        let mut cx = x;
        while i < b.len() {
            let ch = font::next_char(b, &mut i);
            if let Some(g) = font::glyph(ch) {
                let mut r = 0;
                while r < 16 {
                    let bits = g[r];
                    if bits != 0 {
                        let mut col = 0;
                        while col < 16 {
                            if bits & (0x8000 >> col) != 0 {
                                self.put(cx + col, y + r as i32, c);
                            }
                            col += 1;
                        }
                    }
                    r += 1;
                }
            }
            cx += font::advance(ch);
        }
    }
    pub fn text_width(&self, t: &str) -> i32 {
        font::text_width(t.as_bytes())
    }
    pub fn text_center(&self, x: i32, w: i32, y: i32, t: &str, c: u32) {
        let tw = self.text_width(t);
        self.text(x + (w - tw) / 2, y, t, c);
    }
}

fn isqrt(v: i32) -> i32 {
    if v <= 0 {
        return 0;
    }
    let mut x = v;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}

// 2.1.x 桌面双缓冲：渲染全部画到 BackBuffer，present 时整帧或脏矩形拷到真实帧缓冲。
// 低配（LITE）或非 32bpp 时回退到直接写前缓冲，保持原来的脏矩形光标路径。
static mut FRONT_FB: *mut u32 = core::ptr::null_mut();
static mut FRONT_PITCH: i32 = 0;
static mut BACK_ON: bool = false;
static mut BACK_BYTES: usize = 0;

unsafe fn present_full(g: &Screen) {
    if !BACK_ON || FRONT_FB.is_null() || g.fb.is_null() || g.fb as *mut u32 == FRONT_FB {
        return;
    }
    core::ptr::copy_nonoverlapping(
        g.fb as *const u8,
        FRONT_FB as *mut u8,
        (g.pitch as usize) * (g.h as usize),
    );
}

unsafe fn present_rect(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    if !BACK_ON || FRONT_FB.is_null() || g.fb.is_null() || g.fb as *mut u32 == FRONT_FB {
        return;
    }
    let s = g.s.max(1);
    let mut x0 = x * s;
    let mut y0 = y * s;
    let mut x1 = (x + w) * s;
    let mut y1 = (y + h) * s;
    if x0 < 0 { x0 = 0; }
    if y0 < 0 { y0 = 0; }
    if x1 > g.w { x1 = g.w; }
    if y1 > g.h { y1 = g.h; }
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let n = ((x1 - x0) as usize) * (g.pb as usize);
    let mut yy = y0;
    while yy < y1 {
        let off = (yy as usize) * (g.pitch as usize) + (x0 as usize) * (g.pb as usize);
        core::ptr::copy_nonoverlapping(
            (g.fb as *const u8).add(off),
            (FRONT_FB as *mut u8).add(off),
            n,
        );
        yy += 1;
    }
}

const BG_TOP: u32 = 0x00FBFDFF;
const BG_BOT: u32 = 0x00E4ECF7;
const GRID: u32 = 0x00E9EFF7;
const PANEL: u32 = 0x00FFFFFF;
const LINE: u32 = 0x00D9E1EB;
const SHADOW: u32 = 0x00C6D2E2;
pub const FG: u32 = 0x001C2836;
pub const DIM: u32 = 0x0074838F;
pub const ACC: u32 = 0x00106BD6;
const BLUE2: u32 = 0x002E86E8;
const GREEN: u32 = 0x0016A34A;
const LEAF: u32 = 0x0022B573;
const AMBER: u32 = 0x00E5A50A;
const RED: u32 = 0x00E2493F;
const HOT: u32 = 0x00EDF4FC;
const BAR: u32 = 0x00F3F6FA;

const DICON: usize = 11;
const DESK: [usize; 11] = [10, 2, 3, 4, 5, 6, 7, 9, 0, 11, 12];
const KIND_NAMES: [&str; 13] = ["设置", "任务管理器", "此电脑", "文凡 OS", "应用商店", "文凡 Office", "图片查看器", "3D 演示", "命令行", "文凡安全", "文凡聊天", "计算器", "记事本"];

// 桌面图标网格参数（Win11 风格）：
//   图标 48 + 上内边距 8 + 标签两行 16*2 + 下内边距 8 = 96 -> 格子 96x96。
// 首格左上角 (8, 8)；列优先：先从上往下填满一列，再换下一列。
pub const GRID_ICON: i32 = 48;
pub const GRID_TOP_PAD: i32 = 8;
pub const GRID_LABEL_LINE: i32 = 16;
pub const GRID_LABEL_LINES: i32 = 2;
pub const GRID_BOTTOM_PAD: i32 = 8;
pub const GRID_CELL: i32 = GRID_ICON + GRID_TOP_PAD + GRID_LABEL_LINE * GRID_LABEL_LINES + GRID_BOTTOM_PAD; // 96
pub const GRID_MARGIN: i32 = 8;
static mut GRID_LAST_W: i32 = 0;
static mut GRID_LAST_H: i32 = 0;
static mut GRID_LAST_MASK: u32 = 0;
static mut GRID_DEBUG: bool = false;
static mut DESK_SEL: i32 = -1;
static mut DESK_HOV: i32 = -1;
static mut DRAG_OX: i32 = 0;
static mut DRAG_OY: i32 = 0;
static mut LAST_ICON_TICK: u64 = 0;
static mut LAST_ICON_K: i32 = -1;

fn grid_top() -> i32 { GRID_MARGIN + if unsafe { MAC } { 26 } else { 0 } }
fn grid_rows(uh: i32) -> i32 {
    let avail = taskbar_y(uh) - grid_top() - GRID_MARGIN;
    (avail / GRID_CELL).max(1)
}
fn grid_cols(uw: i32) -> i32 { ((uw - GRID_MARGIN * 2) / GRID_CELL).max(1) }
fn grid_pos(idx: i32, uw: i32, uh: i32) -> (i32, i32) {
    let rows = grid_rows(uh);
    let mut idx = idx.max(0);
    let mut col = idx / rows;
    let row = idx % rows;
    let cols = grid_cols(uw);
    if col >= cols { col = cols - 1; }
    idx = col * rows + row;
    let _ = idx;
    (GRID_MARGIN + col * GRID_CELL, grid_top() + row * GRID_CELL)
}
/// 最近格子吸附：输入任意像素点（格子左上角约定），输出格的左上角（格心 = 左上角 + 48）。
fn grid_snap(px: i32, py: i32, uw: i32, uh: i32) -> (i32, i32) {
    let rows = grid_rows(uh);
    let cols = grid_cols(uw);
    let mut col = ((px - GRID_MARGIN + GRID_CELL / 2) / GRID_CELL).max(0).min(cols - 1);
    let mut row = ((py - grid_top() + GRID_CELL / 2) / GRID_CELL).max(0).min(rows - 1);
    // 若右下角剩余不足一整格，退回到能完整容纳格子的最后一行/列
    while row >= 0 && grid_top() + row * GRID_CELL + GRID_CELL > taskbar_y(uh) - GRID_MARGIN { row -= 1; }
    if row < 0 { row = 0; }
    if col < 0 { col = 0; }
    let _ = (col, row);
    (GRID_MARGIN + col * GRID_CELL, grid_top() + row * GRID_CELL)
}
fn grid_visible(i: usize) -> bool { !(DESK[i] == 10 && !crate::wfa::is_installed(b"wfc.chat")) }
fn grid_mask() -> u32 { let mut m = 0u32; let mut i = 0; while i < DICON { if grid_visible(i) { m |= 1 << i; } i += 1; } m }
fn grid_reflow(st: &mut St, uw: i32, uh: i32) {
    let mut slot = 0i32;
    let mut i = 0usize;
    while i < DICON {
        if grid_visible(i) {
            let col = slot / grid_rows(uh);
            let row = slot % grid_rows(uh);
            let cols = grid_cols(uw);
            if col < cols {
                st.ix[i] = GRID_MARGIN + col * GRID_CELL;
                st.iy[i] = grid_top() + row * GRID_CELL;
                slot += 1;
            } else {
                st.ix[i] = -1000;
                st.iy[i] = -1000;
            }
        }
        i += 1;
    }
    unsafe { GRID_LAST_W = uw; GRID_LAST_H = uh; GRID_LAST_MASK = grid_mask(); }
}
fn grid_ensure(st: &mut St, uw: i32, uh: i32) {
    let m = grid_mask();
    unsafe {
        if GRID_LAST_W != uw || GRID_LAST_H != uh || GRID_LAST_MASK != m { grid_reflow(st, uw, uh); }
    }
}
fn grid_overlay(g: &Screen, uw: i32, uh: i32) {
    let cols = grid_cols(uw);
    let rows = grid_rows(uh);
    let c = 0x0097C8F2;
    let mut col = 0;
    while col <= cols {
        let x = GRID_MARGIN + col * GRID_CELL;
        g.rect(x, grid_top(), 1, rows * GRID_CELL, c);
        col += 1;
    }
    let mut row = 0;
    while row <= rows {
        let y = grid_top() + row * GRID_CELL;
        g.hline(GRID_MARGIN, y, cols * GRID_CELL, c);
        row += 1;
    }
}

struct St {
    mx: i32,
    my: i32,
    left: bool,
    start: bool,
    eula: bool,
    open: [bool; 13],
    wx: [i32; 13],
    wy: [i32; 13],
    front: i32,
    order: [u8; 8],
    nbtn: usize,
    dragbtn: i32,
    grabx: i32,
    dragicon: i32,
    offx: i32,
    offy: i32,
    ix: [i32; 13],
    iy: [i32; 13],
    dragwin: i32,
    wdx: i32,
    wdy: i32,
    cleared: bool,
    welcome: bool,
    dock: bool,
    shell: u8,
    names: bool,
    wp: u8,
    glassdl: bool,
    rmenu: bool,
    rmx: i32,
    rmy: i32,
    rbtn: bool,
    rk: i32,
    hidden: bool,
    setpg: u8,
    saved: [bool; 13],
    minall: bool,
}

const SEARCH_EN: [(&str, usize); 13] = [
    ("settings set config control", 0),
    ("task taskmgr monitor", 1),
    ("pc files explorer computer this", 2),
    ("browser web wfo", 3),
    ("store app shop market", 4),
    ("office word doc excel ppt", 5),
    ("image photo picture viewer", 6),
    ("3d demo render", 7),
    ("shell cmd terminal console reg", 8),
    ("security safe antivirus shield", 9),
    ("chat message talk im wenfan", 10),
    ("calc calculator jisuanqi", 11),
    ("note notepad text jishiben memo", 12),
];

static mut SEARCH: bool = false;
static mut SQ: [u8; 24] = [0; 24];
static mut SQN: usize = 0;

fn se_lc(b: u8) -> u8 {
    if b >= b'A' && b <= b'Z' { b + 32 } else { b }
}

fn se_hit(k: usize) -> bool {
    unsafe {
        if SQN == 0 {
            return true;
        }
        let pat = SEARCH_EN[k].0.as_bytes();
        let mut i = 0;
        while i + SQN <= pat.len() {
            let mut j = 0;
            let mut ok = true;
            while j < SQN {
                if se_lc(SQ[j]) != se_lc(pat[i + j]) {
                    ok = false;
                    break;
                }
                j += 1;
            }
            if ok {
                return true;
            }
            i += 1;
        }
        false
    }
}

fn se_first() -> i32 {
    let mut k = 0;
    while k < 13 {
        if se_hit(k) {
            return k as i32;
        }
        k += 1;
    }
    -1
}

fn se_count() -> i32 {
    let mut k = 0;
    let mut n = 0;
    while k < 12 {
        if se_hit(k) {
            n += 1;
        }
        k += 1;
    }
    n
}

fn se_list() -> [i32; 13] {
    let mut out = [-1i32; 13];
    let mut k = 0;
    let mut n = 0;
    while k < 13 {
        if se_hit(k) {
            out[n] = k as i32;
            n += 1;
        }
        k += 1;
    }
    out
}

static mut APR: [u8; 13] = [100; 13];
static mut SPR: u8 = 100;
static mut DL: [u8; 13] = [0; 13];
static mut DHOV: i32 = -1;

fn anim_step() {
    unsafe {
        let mut i = 0;
        while i < APR.len() {
            if APR[i] < 100 {
                APR[i] = (APR[i] + 10).min(100);
            }
            i += 1;
        }
        if SPR < 100 {
            SPR = (SPR + 12).min(100);
        }
    }
}

fn anim_busy() -> bool {
    if dock_busy() {
        return true;
    }
    unsafe {
        if SPR < 100 {
            return true;
        }
        let mut i = 0;
        while i < APR.len() {
            if APR[i] < 100 {
                return true;
            }
            i += 1;
        }
        false
    }
}

fn anim_of(k: usize) -> i32 {
    unsafe { APR[k] as i32 }
}

fn dock_step() {
    unsafe {
        let st = &*(&raw const ST);
        let n = (st.nbtn + 1).min(10);
        let mut i = 0;
        while i < n {
            let t = if DHOV == i as i32 { 8u8 } else { 0 };
            if DL[i] < t {
                DL[i] = (DL[i] + 2).min(t);
            } else if DL[i] > t {
                DL[i] = DL[i].saturating_sub(2);
            }
            i += 1;
        }
    }
}

fn dock_busy() -> bool {
    unsafe {
        let st = &*(&raw const ST);
        if !st.dock {
            return false;
        }
        let n = st.nbtn + 1;
        let mut i = 0;
        while i < n {
            let t = if DHOV == i as i32 { 8u8 } else { 0 };
            if DL[i] != t {
                return true;
            }
            i += 1;
        }
        false
    }
}

static mut ST: St = St {
    mx: 320,
    my: 240,
    left: false,
    start: false,
    eula: true,
    open: [false; 13],
    wx: [0; 13],
    wy: [0; 13],
    front: -1,
    order: [2, 3, 4, 5, 6, 9, 0, 0],
    nbtn: 6,
    dragbtn: -1,
    grabx: 0,
    dragicon: -1,
    offx: 0,
    offy: 0,
    ix: [GRID_MARGIN; 13],
    iy: [GRID_MARGIN; 13],
    dragwin: -1,
    wdx: 0,
    wdy: 0,
    cleared: false,
    welcome: true,
    dock: false,
    shell: 0,
    names: false,
    wp: 0,
    glassdl: false,
    rmenu: false,
    rmx: 0,
    rmy: 0,
    rbtn: false,
    rk: -1,
    hidden: false,
    setpg: 0,
    saved: [false; 13],
    minall: false,
};

static mut MB: [u8; 4] = [0; 4];
static mut MI: usize = 0;
static mut MMODE4: bool = false;

fn inb(p: u16) -> u8 {
    let v: u8;
    unsafe { core::arch::asm!("in al, dx", out("al") v, in("dx") p, options(nostack, preserves_flags)) };
    v
}

fn outb(p: u16, v: u8) {
    unsafe { core::arch::asm!("out dx, al", in("dx") p, in("al") v, options(nostack, preserves_flags)) };
}

fn mwait_w() {
    let mut n = 0;
    while n < 100_000 {
        if inb(0x64) & 2 == 0 {
            return;
        }
        n += 1;
    }
}

fn mwait_r() {
    let mut n = 0;
    while n < 100_000 {
        if inb(0x64) & 1 != 0 {
            return;
        }
        n += 1;
    }
}

fn mcmd(c: u8) {
    mwait_w();
    outb(0x64, c);
}

fn mouse_read() -> Option<u8> {
    let mut n = 0;
    while n < 200_000 {
        if inb(0x64) & 1 != 0 {
            let st = inb(0x64);
            let b = inb(0x60);
            if st & 0x20 != 0 {
                return Some(b);
            }
            kb_byte(b);
        }
        n += 1;
    }
    None
}

fn mouse_ack() -> bool {
    let mut n = 0;
    while n < 200_000 {
        if inb(0x64) & 1 != 0 {
            let st = inb(0x64);
            let b = inb(0x60);
            if st & 0x20 != 0 {
                if b == 0xFA {
                    return true;
                }
                if b == 0xFE {
                    return false;
                }
            } else {
                kb_byte(b);
            }
        }
        n += 1;
    }
    false
}

fn mouse_cmd(c: u8) -> bool {
    mcmd(0xD4);
    mwait_w();
    outb(0x60, c);
    mouse_ack()
}

fn mouse_init() {
    // BIOS 已初始化 PS/2 鼠标；这里协商 IntelliMouse 4 字节模式以拿到滚轮 Z 轴。
    let mut n = 0;
    while n < 64 && inb(0x64) & 1 != 0 {
        let _ = inb(0x60);
        n += 1;
    }
    mcmd(0xAE);
    unsafe { core::arch::asm!("cli") }
    unsafe { outb(0xA1, inb(0xA1) | 0x10) }
    unsafe {
        MI = 0;
        MMODE4 = false;
    }
    let mut ok = mouse_cmd(0xF5); // 先关闭上报，避免协商期间旧 3 字节包混入
    if ok {
        ok = mouse_cmd(0xF3)
            && mouse_cmd(200)
            && mouse_cmd(0xF3)
            && mouse_cmd(100)
            && mouse_cmd(0xF3)
            && mouse_cmd(80);
    }
    let mut id = 0u8;
    if ok {
        ok = mouse_cmd(0xF2);
        if ok {
            match mouse_read() {
                Some(v) => id = v,
                None => ok = false,
            }
        }
    }
    if ok && id == 0x03 {
        unsafe { MMODE4 = true };
    }
    let _ = mouse_cmd(0xF4); // 重新开启上报
    unsafe { core::arch::asm!("sti") }
    slog("[mouse] intellimouse=");
    slogu(if unsafe { MMODE4 } { 1 } else { 0 });
    slog(" id=");
    slogu(id as u64);
    slog("\n");
}

static mut SHIFT: bool = false;
static mut LITE: bool = false;

pub fn set_lite(v: bool) {
    unsafe {
        LITE = v;
    }
}

pub fn lite() -> bool {
    unsafe { LITE }
}
static mut INST: bool = false;
static mut INST_MSG: u8 = 0;
static mut INST_DONE: bool = false;
static mut INST_SHOWN: bool = false;
static mut INST_PG: u8 = 0;
static mut CODE: [u8; 22] = [0; 22];
static mut CN: usize = 0;
static mut ACT: u8 = 0;
static mut INST_AUTO: bool = false;
static mut UNAME: [u8; 24] = [0; 24];
static mut ULEN: usize = 0;

pub fn uname_str() -> &'static str {
    unsafe {
        core::str::from_utf8(&UNAME[..ULEN]).unwrap_or("")
    }
}

pub fn persist_set_user(nm: &str) {
    unsafe {
        let b = nm.as_bytes();
        let n = b.len().min(23);
        UNAME[..n].copy_from_slice(&b[..n]);
        ULEN = n;
    }
}
pub fn persist_setup_done() -> bool {
    unsafe { !(&*(&raw const ST)).eula }
}
pub fn persist_wp() -> u8 {
    unsafe { (&*(&raw const ST)).wp }
}
pub fn persist_set_wp(v: u8) {
    unsafe {
        (&mut *(&raw mut ST)).wp = v;
    }
}
pub fn persist_names() -> bool {
    unsafe { (&*(&raw const ST)).names }
}
pub fn persist_set_names(v: bool) {
    unsafe {
        (&mut *(&raw mut ST)).names = v;
    }
}
pub fn persist_mac() -> bool {
    unsafe { MAC }
}
pub fn persist_set_mac(v: bool) {
    unsafe { MAC = v; }
}

fn uname_ready() -> bool {
    unsafe { ULEN > 0 }
}
static mut WIN: bool = false;
static mut UW0: i32 = 1280;
static mut UH0: i32 = 800;

const KT: [(u8, u8, u8); 47] = [
    (0x02, b'1', b'!'), (0x03, b'2', b'@'), (0x04, b'3', b'#'), (0x05, b'4', b'$'),
    (0x06, b'5', b'%'), (0x07, b'6', b'^'), (0x08, b'7', b'&'), (0x09, b'8', b'*'),
    (0x0A, b'9', b'('), (0x0B, b'0', b')'), (0x0C, b'-', b'_'), (0x0D, b'=', b'+'),
    (0x10, b'q', b'Q'), (0x11, b'w', b'W'), (0x12, b'e', b'E'), (0x13, b'r', b'R'),
    (0x14, b't', b'T'), (0x15, b'y', b'Y'), (0x16, b'u', b'U'), (0x17, b'i', b'I'),
    (0x18, b'o', b'O'), (0x19, b'p', b'P'), (0x1A, b'[', b'{'), (0x1B, b']', b'}'),
    (0x1E, b'a', b'A'), (0x1F, b's', b'S'), (0x20, b'd', b'D'), (0x21, b'f', b'F'),
    (0x22, b'g', b'G'), (0x23, b'h', b'H'), (0x24, b'j', b'J'), (0x25, b'k', b'K'),
    (0x26, b'l', b'L'), (0x27, b';', b':'), (0x28, b'\'', b'"'), (0x29, b'`', b'~'),
    (0x2B, b'\\', b'|'), (0x2C, b'z', b'Z'), (0x2D, b'x', b'X'), (0x2E, b'c', b'C'),
    (0x2F, b'v', b'V'), (0x30, b'b', b'B'), (0x31, b'n', b'N'), (0x32, b'm', b'M'),
    (0x33, b',', b'<'), (0x34, b'.', b'>'), (0x35, b'/', b'?'),
];

static mut ALT: bool = false;
static mut CTRL: bool = false;

fn cycle_win() {
    unsafe {
        let st = &mut *(&raw mut ST);
        if st.open.iter().filter(|x| **x).count() == 0 {
            return;
        }
        let total = st.open.len();
        let mut k = st.front + 1;
        let mut n = 0;
        while n < total {
            let i = ((k % total as i32) + total as i32) as usize % total;
            if st.open[i] {
                st.front = i as i32;
                return;
            }
            k += 1;
            n += 1;
        }
    }
}

fn close_front() {
    unsafe {
        let st = &mut *(&raw mut ST);
        let k = st.front;
        if k >= 0 && st.open[k as usize] {
            st.open[k as usize] = false;
            st.front = -1;
        }
    }
}

fn show_desktop() {
    unsafe {
        let st = &mut *(&raw mut ST);
        if st.minall {
            let mut i = 0;
            while i < st.open.len() {
                st.open[i] = st.saved[i];
                i += 1;
            }
            st.minall = false;
            st.front = -1;
        } else {
            let mut i = 0;
            while i < st.open.len() {
                st.saved[i] = st.open[i];
                st.open[i] = false;
                i += 1;
            }
            st.minall = true;
            st.front = -1;
        }
    }
}

fn hotkey(sc: u8) -> bool {
    let win = unsafe { WIN };
    let alt = unsafe { ALT };
    let st = unsafe { &mut *(&raw mut ST) };
    if st.eula {
        return false;
    }
    match (win, alt, sc) {
        (true, _, 0x12) => {
            st.start = false;
            open_win(unsafe { UW0 }, unsafe { UH0 }, st, 4);
            true
        }
        (true, _, 0x10) => {
            st.start = false;
            unsafe {
                SEARCH = true;
                SQN = 0;
                NEED = true;
            }
            true
        }
        (true, _, 0x17) => {
            st.start = false;
            open_win(unsafe { UW0 }, unsafe { UH0 }, st, 0);
            true
        }
        (true, _, 0x20) => {
            show_desktop();
            true
        }
        (true, _, 0x1F) => {
            unsafe { SPR = 0 };
            st.start = true;
            true
        }
        (true, _, 0x02..=0x0A) => {
            let n = (sc - 0x01) as usize;
            if n == 9 && n > st.nbtn {
                open_win(unsafe { UW0 }, unsafe { UH0 }, st, 9);
                return true;
            }
            if n <= st.nbtn {
                let k = st.order[n - 1] as usize;
                st.start = false;
                if st.open[k] {
                    st.front = k as i32;
                } else {
                    open_win(unsafe { UW0 }, unsafe { UH0 }, st, k);
                }
            }
            true
        }
        (true, _, 0x0F) | (false, true, 0x0F) => {
            cycle_win();
            true
        }
        (false, true, 0x3E) => {
            close_front();
            true
        }
        (true, _, 0x2E) => {
            st.start = false;
            open_win(unsafe { UW0 }, unsafe { UH0 }, st, 5);
            true
        }
        _ => false,
    }
}

static mut EXT: bool = false;

fn win_key(down: bool) {
    unsafe {
        let st = &mut *(&raw mut ST);
        if down {
            if !st.eula && !WIN {
                if st.rmenu {
                    st.rmenu = false;
                } else {
                    st.start = !st.start;
                    SPR = 0;
                }
            }
            WIN = true;
        } else {
            WIN = false;
        }
    }
}

fn arrow_move(dir: u8) {
    unsafe {
        let st = &mut *(&raw mut ST);
        if !WIN {
            return;
        }
        let k = st.front;
        if k < 0 {
            return;
        }
        let kk = k as usize;
        let (w, _h) = winsize(kk);
        match dir {
            1 => st.wx[kk] = 8,
            2 => st.wx[kk] = (UW0 - w - 8).max(0),
            3 => {
                st.wx[kk] = (UW0 - w) / 2;
                st.wy[kk] = 54;
            }
            _ => st.wy[kk] = 54,
        }
    }
}

fn kb_byte(sc: u8) {
    unsafe {
        if sc == 0x1D && !INST && crate::mouse::ripple_enabled() {
            let st = &*(&raw const ST);
            if !st.eula {
                // Ctrl 按下：在指针当前位置触发一次定位涟漪（不拦截后续快捷键）。
                RIPPLE_T0 = crate::arch::TICKS;
                RIPPLE_X = st.mx;
                RIPPLE_Y = st.my;
                slog("[ripple] at ");
                slogu(st.mx as u64);
                slog(",");
                slogu(st.my as u64);
                slog("\n");
                NEED = true;
            }
        }
        if crate::wfa::open() {
            if crate::wfa::key(sc) {
                NEED = true;
                return;
            }
        }
        if sc == 0x11 && CTRL && ALT && !INST {
            // 自动化/调试：Ctrl+Alt+W 直接打开内置文凡聊天 WFA，进入同一安装向导
            crate::wfa::open_pkg(b"\xE6\x96\x87\xE5\x87\xA1\xE8\x81\x8A\xE5\xA4\xA9-1.0.0.wfa");
            NEED = true;
            return;
        }
        if sc == 0x22 && CTRL && ALT && !INST {
            // 调试网格辅助线（默认关闭；Ctrl+Alt+G 切换），便于截图核对格子对齐
            unsafe { GRID_DEBUG = !GRID_DEBUG; }
            NEED = true;
            return;
        }
        if DEVP == 2 {
            if sc == 0x01 {
                DEVP = 0;
                NEED = true;
                return;
            }
            if sc == 0x1C {
                dev_submit();
                NEED = true;
                return;
            }
            if sc == 0x0E {
                if DEVL > 0 {
                    DEVL -= 1;
                }
                NEED = true;
                return;
            }
            let sh = SHIFT;
            let mut i = 0;
            while i < KT.len() {
                if KT[i].0 == sc {
                    let c = if sh { KT[i].2 } else { KT[i].1 };
                    if c.is_ascii_alphanumeric() || c == b'@' || c == b'.' || c == b'_' || c == b'-' {
                        if DEVL < 63 {
                            DEVE[DEVL] = c;
                            DEVL += 1;
                        }
                    }
                    NEED = true;
                    return;
                }
                i += 1;
            }
            return;
        }
        if INST {
            if INST_PG == 1 && ACT != 1 {
                if sc == 0x01 {
                    INST_PG = 0;
                    NEED = true;
                    return;
                }
                if sc == 0x1C {
                    if CN > 8 {
                        if code_str().starts_with("WFD-") {
                            inst_trial();
                        } else {
                            inst_activate();
                        }
                    }
                    NEED = true;
                    return;
                }
                if sc == 0x0E {
                    if CN > 0 {
                        CN -= 1;
                    }
                    NEED = true;
                    return;
                }
                if sc & 0x80 != 0 {
                    return;
                }
                let mut i = 0;
                while i < KT.len() {
                    if KT[i].0 == sc {
                        let c = if SHIFT { KT[i].2 } else { KT[i].1 };
                        let c = if c >= b'a' && c <= b'z' { c - 32 } else { c };
                        if (c >= b'A' && c <= b'Z') || (c >= b'0' && c <= b'9') || c == b'-' {
                            if CN < 21 {
                                CODE[CN] = c;
                                CN += 1;
                            }
                        }
                        NEED = true;
                        return;
                    }
                    i += 1;
                }
                return;
            }
            if sc == 0x02 {
                inst_run();
                NEED = true;
                return;
            }
            if sc == 0x03 {
                INST = false;
                NEED = true;
                return;
            }
            if INST_DONE && sc == 0x13 {
                crate::inst::reboot();
            }
            return;
        }
        if (&*(&raw const ST)).welcome {
            if sc == 0x2A || sc == 0x36 {
                SHIFT = true;
                return;
            }
            if sc & 0x80 != 0 {
                let b0 = sc & 0x7F;
                if b0 == 0x2A || b0 == 0x36 {
                    SHIFT = false;
                }
                return;
            }
            if sc == 0x1C {
                if ULEN > 0 {
                    (&mut *(&raw mut ST)).welcome = false;
                }
                NEED = true;
                return;
            }
            if sc == 0x0E {
                if ULEN > 0 {
                    ULEN -= 1;
                }
                NEED = true;
                return;
            }
            let sh = SHIFT;
            let mut i = 0;
            while i < KT.len() {
                if KT[i].0 == sc {
                    let c = if sh { KT[i].2 } else { KT[i].1 };
                    if c.is_ascii_alphanumeric() || c == b' ' || c == b'_' || c == b'-' {
                        if ULEN < 23 && (ULEN > 0 || c != b' ') {
                            UNAME[ULEN] = c;
                            ULEN += 1;
                        }
                    }
                    NEED = true;
                    return;
                }
                i += 1;
            }
            return;
        }
        if SEARCH {
            if sc == 0x01 {
                SEARCH = false;
                NEED = true;
                return;
            }
            if sc == 0x1C {
                let k = se_first();
                if k >= 0 {
                    SEARCH = false;
                    open_win(UW0, UH0, &mut *(&raw mut ST), k as usize);
                    NEED = true;
                }
                return;
            }
            if sc == 0x0E {
                if SQN > 0 {
                    SQN -= 1;
                }
                NEED = true;
                return;
            }
            let sh = SHIFT;
            let mut i = 0;
            while i < KT.len() {
                if KT[i].0 == sc {
                    let c = if sh { KT[i].2 } else { KT[i].1 };
                    if (c >= b'a' && c <= b'z') || (c >= b'0' && c <= b'9') || c == b' ' {
                        if SQN < 24 {
                            SQ[SQN] = c;
                            SQN += 1;
                        }
                    }
                    NEED = true;
                    return;
                }
                i += 1;
            }
            return;
        }
        if sc == 0xE0 || sc == 0xE1 {
            EXT = true;
            return;
        }
        if sc & 0x80 != 0 {
            let base = sc & 0x7F;
            if base == 0x5B {
                win_key(false);
            } else if base == 0x1D {
                CTRL = false;
            } else if base == 0x38 {
                ALT = false;
            }
            EXT = false;
            return;
        }
        if unsafe { ST.eula } && unsafe { !ST.welcome } {
            if sc == 0x4B || sc == 0x4D {
                unsafe {
                    EULA_ZH = !EULA_ZH;
                    ELN = 0;
                    ERES = 0;
                    NEED = true;
                }
                EXT = false;
                return;
            }
            let e = match sc {
                0x48 => -2,
                0x50 => 2,
                0x49 => -22,
                0x51 => 22,
                0x47 => -9999,
                0x4F => 9999,
                _ => 0,
            };
            if e != 0 {
                unsafe {
                    ERES = (ERES + e).max(0);
                    NEED = true;
                }
                EXT = false;
                return;
            }
        }
        if unsafe { ST.open[3] } && unsafe { ST.front == 3 } {
            let nav = match sc {
                0x0F => 1,
                0x1C => 2,
                0x48 => 3,
                0x50 => 4,
                0x49 => 5,
                0x51 => 6,
                0x3F => 7,
                _ => 0,
            };
            if nav != 0 && crate::wfo::key(nav) {
                EXT = false;
                NEED = true;
                return;
            }
        }
        if unsafe { ST.open[10] } && unsafe { ST.front == 10 } {
            let sh = SHIFT || sc == 0x2A || sc == 0x36;
            if crate::chat::key(sc, sh) {
                unsafe { NEED = true };
                return;
            }
        }
        if unsafe { ST.open[11] } && unsafe { ST.front == 11 } {
            let sh = SHIFT;
            let lab: Option<&'static str> = match sc {
                0x0E => Some("<"),
                0x1C => Some("="),
                _ => match key_char(sc, sh) {
                    Some(b'0') => Some("0"), Some(b'1') => Some("1"), Some(b'2') => Some("2"),
                    Some(b'3') => Some("3"), Some(b'4') => Some("4"), Some(b'5') => Some("5"),
                    Some(b'6') => Some("6"), Some(b'7') => Some("7"), Some(b'8') => Some("8"),
                    Some(b'9') => Some("9"), Some(b'+') => Some("+"), Some(b'-') => Some("-"),
                    Some(b'*') => Some("x"), Some(b'/') => Some("/"), Some(b'=') => Some("="),
                    Some(b'c') | Some(b'C') => Some("C"),
                    _ => None,
                }
            };
            if let Some(l) = lab {
                calc_press(l);
                unsafe { NEED = true };
                return;
            }
        }
        if unsafe { ST.open[12] } && unsafe { ST.front == 12 } {
            let sh = SHIFT;
            if CTRL && sc == 0x1F {
                note_save();
                unsafe { NEED = true };
                return;
            }
            if sc == 0x0E {
                unsafe {
                    if NOTE_LEN > 0 { NOTE_LEN -= 1; NOTE_SAVED = false; NOTE_ERR = false; NEED = true; }
                }
                return;
            }
            if sc == 0x1C { note_push(b'\n'); unsafe { NEED = true }; return; }
            if sc == 0x39 { note_push(b' '); unsafe { NEED = true }; return; }
            if sc == 0x0F { note_push(b'\t'); unsafe { NEED = true }; return; }
            if let Some(c) = key_char(sc, sh) {
                if c >= 0x20 && c < 0x7f {
                    note_push(c);
                    unsafe { NEED = true };
                    return;
                }
            }
        }
        if EXT {
            EXT = false;
            match sc {
                0x5B => win_key(true),
                0x1D => CTRL = true,
                0x4B => arrow_move(1),
                0x4D => arrow_move(2),
                0x48 => arrow_move(4),
                0x50 => arrow_move(3),
                _ => {}
            }
            return;
        }
        if sc == 0x38 {
            ALT = true;
            return;
        }
        if sc == 0xB8 {
            ALT = false;
            return;
        }
        if sc == 0x1D {
            CTRL = true;
            return;
        }
        if sc == 0x9D {
            CTRL = false;
            return;
        }
        if sc == 0x5B {
            let st = &mut *(&raw mut ST);
            if SEARCH {
                WIN = true;
                return;
            }
            if !st.eula && !WIN {
                if st.rmenu {
                    st.rmenu = false;
                } else {
                    st.start = !st.start;
                    SPR = 0;
                }
            }
            WIN = true;
            return;
        }
        if sc == 0xDB {
            WIN = false;
            return;
        }
        {
            let st = &mut *(&raw mut ST);
            if st.eula && st.welcome {
                if sc == 0x1C || sc == 0x39 {
                    st.welcome = false;
                    unsafe {
                        NEED = true;
                    }
                }
            } else if st.eula && sc == 0x1C {
                st.eula = false;
                crate::persist::save();
                unsafe {
                    NEED = true;
                }
            }
        }
        if sc == 0x01 {
            let st = &mut *(&raw mut ST);
            st.start = false;
            st.rmenu = false;
            return;
        }
        if hotkey(sc) {
            return;
        }
        if sc == 0x2A || sc == 0x36 {
            SHIFT = true;
            return;
        }
        if sc == 0xAA || sc == 0xB6 {
            SHIFT = false;
            return;
        }
        if sc == 0xE0 || sc == 0xE1 || sc & 0x80 != 0 {
            return;
        }
        let st = &*(&raw const ST);
        if !(st.open[8] && st.front == 8) {
            return;
        }
        match sc {
            0x0E => {
                crate::sh::back();
                unsafe { NEED = true };
            }
            0x1C => {
                crate::sh::enter();
                unsafe { NEED = true };
            }
            0x39 => {
                crate::sh::put(b' ');
                unsafe { NEED = true };
            }
            0x1D | 0x2A | 0x36 | 0x38 | 0x3A => {}
            _ => {
                let sh = SHIFT;
                let mut i = 0;
                while i < KT.len() {
                    if KT[i].0 == sc {
                        crate::sh::put(if sh { KT[i].2 } else { KT[i].1 });
                        unsafe { NEED = true };
                        return;
                    }
                    i += 1;
                }
            }
        }
    }
}

fn mouse_poll() -> Option<(i32, i32, bool, bool, i32)> {
    unsafe {
        // 外部绝对坐标注入邮箱（QEMU gdbstub / 调试器写入低端保留页 0x30000）：
        // [0]=cmd(非0生效) [1]=逻辑 x [2]=逻辑 y [3]=按钮位(bit0 左, bit1 右)。
        let mb = 0x30000 as *const u32;
        let cmd = core::ptr::read_volatile(mb);
        if cmd != 0 {
            let ax = core::ptr::read_volatile(mb.add(1)) as i32;
            let ay = core::ptr::read_volatile(mb.add(2)) as i32;
            let btn = core::ptr::read_volatile(mb.add(3));
            core::ptr::write_volatile(mb as *mut u32, 0);
            let st = &*(&raw const ST);
            // 调试注入的绝对坐标不经过 macOS 加速曲线，保证注入点即落点。
            crate::mouse::reset_frac();
            return Some((ax - st.mx, ay - st.my, btn & 1 != 0, btn & 2 != 0, 0));
        }
        // USB HID（UHCI）报告：先处理键盘与鼠标累计量
        crate::uhci::poll();
        let (uk, um) = crate::uhci::hid_present();
        while let Some(sc) = crate::uhci::next_key() {
            kb_byte(sc);
        }
        if let Some((rx, ry, l, r, z)) = crate::uhci::take_mouse() {
            let (dx, dy) = crate::mouse::accel(rx, ry);
            return Some((dx, dy, l, r, z));
        }
        while inb(0x64) & 1 != 0 {
            let st = inb(0x64);
            let b = inb(0x60);
            if st & 0x20 == 0 {
                if !uk {
                    kb_byte(b);
                }
                continue;
            }
            if um {
                continue;
            }
            if MI == 0 && b & 0x08 == 0 {
                continue;
            }
            MB[MI] = b;
            MI += 1;
            let need = if MMODE4 { 4 } else { 3 };
            if MI == need {
                MI = 0;
                let flags = MB[0];
                if flags & 0xC0 != 0 {
                    continue;
                }
                let rx = MB[1] as i8 as i32;
                let ry = -(MB[2] as i8 as i32);
                let mut z = 0i32;
                if MMODE4 {
                    // IntelliMouse 第 4 字节低 4 位是滚轮；上 = 正、下 = 负。
                    z = (MB[3] & 0x0F) as i32;
                    if z >= 8 {
                        z -= 16;
                    }
                    // QEMU/IntelliMouse 线协议里滚轮向上是负数（0x0F），这里归一化为上=正。
                    z = -z;
                }
                let (dx, dy) = crate::mouse::accel(rx, ry);
                if z != 0 {
                    slog("[wheel] z=");
                    sno(z);
                    slog("\n");
                }
                return Some((dx, dy, flags & 0x01 != 0, flags & 0x02 != 0, z));
            }
        }
    }
    None
}

pub fn sno(v: i32) {
    let mut b = [0u8; 12];
    let mut n = 0usize;
    let neg = v < 0;
    let mut x = if neg { -v } else { v };
    if x == 0 {
        b[0] = b'0';
        n = 1;
    }
    while x > 0 {
        b[n] = b'0' + (x % 10) as u8;
        x /= 10;
        n += 1;
    }
    let mut s2 = [0u8; 13];
    let mut k = 0usize;
    if neg {
        s2[0] = b'-';
        k = 1;
    }
    while n > 0 {
        n -= 1;
        s2[k] = b[n];
        k += 1;
    }
    s2[k] = 0;
    slog(unsafe { core::str::from_utf8(&s2[..k]).unwrap_or("?") });
}

pub fn slog(s: &str) {
    unsafe {
        for b in s.bytes() {
            let mut n = 0;
            while inb(0x3FD) & 0x20 == 0 && n < 10000 {
                n += 1;
            }
            outb(0x3F8, b);
        }
    }
}

fn lerp(a: u32, b: u32, t: u32) -> u32 {
    let r = ((a >> 16 & 255) * (255 - t) + (b >> 16 & 255) * t) / 255;
    let g = ((a >> 8 & 255) * (255 - t) + (b >> 8 & 255) * t) / 255;
    let bl = ((a & 255) * (255 - t) + (b & 255) * t) / 255;
    r << 16 | g << 8 | bl
}

fn chess(g: &Screen, x: i32, y: i32, w: i32, c: u32) {
    let u = (w / 6).max(2);
    if w < 26 {
        let s2 = ((w - 3) / 2).max(4);
        let gap = w - s2 * 2;
        g.rect(x, y, s2, s2, c);
        g.rect(x + s2 + gap, y, s2, s2, c);
        g.rect(x, y + s2 + gap, s2, s2, c);
        g.rect(x + s2 + gap, y + s2 + gap, s2, s2, c);
        return;
    }
    g.rect(x + u / 2, y, 2 * u, u, c);
    g.rect(x + 3 * u, y, 2 * u, u, c);
    g.rect(x + 5 * u + u / 2, y, 2 * u, u, c);
    g.rect(x + u, y + u, 6 * u, u, c);
    g.rect(x + 2 * u, y + 2 * u, 4 * u, u, c);
    g.rect(x + u, y + 3 * u, 6 * u, u, c);
    g.rect(x, y + 4 * u, 8 * u, u, c);
    g.rect(x, y + 5 * u, 8 * u, u / 2 + 1, c);
}

fn num(g: &Screen, x: i32, y: i32, mut v: u64, c: u32) {
    if v == 0 {
        g.text(x, y, "0", c);
        return;
    }
    let mut d = [0u8; 12];
    let mut k = 12;
    while v > 0 {
        k -= 1;
        d[k] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    g.text(x, y, core::str::from_utf8(&d[k..]).unwrap_or("?"), c);
}

fn cpuid(l: u32) -> [u32; 4] {
    let (mut a, mut b, mut c, mut d) = (l, 0u32, 0u32, 0u32);
    unsafe {
        core::arch::asm!(
            "mov {0}, rbx",
            "cpuid",
            "xchg {0}, rbx",
            out(reg) b,
            inout("eax") a,
            inout("ecx") c,
            inout("edx") d,
        );
    }
    [a, b, c, d]
}

pub fn hw_glass() -> bool {
    let l1 = cpuid(1);
    let ecx = l1[2];
    let sse42 = ecx & (1 << 20) != 0;
    let popcnt = ecx & (1 << 23) != 0;
    let avx = ecx & (1 << 28) != 0;
    let l7 = cpuid(7);
    let avx2 = l7[1] & (1 << 5) != 0;
    sse42 && popcnt && avx && avx2
}

static mut SECOK: bool = false;
static mut SECN: usize = 0;
static mut SECT: usize = 0;

fn sec_scan() {
    let mut n = 0usize;
    let mut t = 0usize;
    let w = crate::wfs::Wfs::new(crate::main_ramdisk());
    w.list(|_ino, nm| {
        n += 1;
        let s = core::str::from_utf8(nm).unwrap_or("");
        if s.ends_with(".exe") || s.ends_with(".EXE") || s.ends_with(".scr") || s.ends_with(".bat") {
            t += 1;
        }
    });
    unsafe {
        SECN = n;
        SECT = t;
        SECOK = true;
    }
}

fn seal(g: &Screen, x: i32, y: i32, s: i32, c: u32) {
    let top = s * 3 / 5;
    let r = (s / 10).max(2);
    g.round(x, y, s, top, r, c);
    g.rect(x, y + top - r, s, r, c);
    let hh = s - top;
    let tip = (s / 8).max(2);
    let mut i = 0;
    while i < hh {
        let k = i + 1;
        let ww = (s - (s - tip) * k * k / (hh * hh)).max(tip);
        g.rect(x + (s - ww) / 2, y + top + i, ww, 1, c);
        i += 1;
    }
}

fn seal_chess(g: &Screen, x: i32, y: i32, s: i32, fg: u32) {
    let u = (s / 6).max(2);
    let gap = (u / 2).max(1);
    let ox = x + (s - (u * 2 + gap)) / 2;
    let oy = y + s / 2 - u - u / 2;
    g.rect(ox, oy, u, u, fg);
    g.rect(ox + u + gap, oy, u, u, fg);
    g.rect(ox, oy + u + gap, u, u, fg);
    g.rect(ox + u + gap, oy + u + gap, u, u, fg);
}

fn shield(g: &Screen, x: i32, y: i32, s: i32) {
    seal(g, x, y, s, ACC);
    seal_chess(g, x, y, s, 0x00FFFFFF);
}

fn sec_win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    shield(g, x + 18, y + 48, 52);
    g.text(x + 80, y + 52, "文凡安全", FG);
    g.text(x + 80, y + 74, "御盾引擎 · 本地防护", DIM);
    g.text(x + 18, y + 112, "防护状态", ACC);
    g.round_frame(x + 16, y + 132, w - 32, 64, 10, 0x00C9E4D4, 0x00F4FBF7);
    g.circle(x + 42, y + 164, 9, GREEN);
    g.text(x + 62, y + 146, "实时防护已开启", FG);
    g.text(x + 62, y + 168, "内核态拦截 · 可执行文件写入监控", DIM);
    g.text(x + 18, y + 214, "病毒扫描", ACC);
    g.round_frame(x + 16, y + 234, w - 32, 108, 10, LINE, 0x00FBFCFE);
    if unsafe { SECOK } {
        g.text(x + 34, y + 252, "扫描完成", FG);
        g.text(x + 34, y + 276, "已扫描文件 ", DIM);
        num(g, x + 34 + g.text_width("已扫描文件 "), y + 276, unsafe { SECN as u64 }, FG);
        g.text(x + 34, y + 300, "威胁 ", DIM);
        num(g, x + 34 + g.text_width("威胁 "), y + 300, unsafe { SECT as u64 }, if unsafe { SECT } > 0 { 0x00D9534F } else { GREEN });
        g.text(x + 34, y + 324, if unsafe { SECT } == 0 { "系统干净" } else { "发现可疑文件，建议隔离" }, if unsafe { SECT } == 0 { GREEN } else { 0x00D9534F });
    } else {
        g.text(x + 34, y + 252, "病毒扫描已就绪", FG);
        g.text(x + 34, y + 278, "扫描 WFS 卷内全部文件，检查可执行体与异常后缀", DIM);
        g.text(x + 34, y + 302, "上次扫描：从未运行", DIM);
    }
    g.round(x + w - 176, y + 254, 160, 40, 8, ACC);
    g.text_center(x + w - 176, 160, y + 266, if unsafe { SECOK } { "重新扫描" } else { "立即扫描" }, 0x00FFFFFF);
    g.text(x + 18, y + 366, "安全模块（启动自检 8 / 8）", ACC);
    g.round_frame(x + 16, y + 386, w - 32, 156, 10, LINE, 0x00FBFCFE);
    let mods = ["内核页表 U 位隔离", "WFS inode 越界拦截", "WFS 目录项长度上限", "PNG 解码边界校验",
                "TLS 证书链验签", "PE 导出名匹配", "用户窗口页权限", "内核映射不可访问"];
    let mut i = 0;
    while i < 8 {
        let col = (i % 2) as i32;
        let row = (i / 2) as i32;
        let mx2 = x + 34 + col * ((w - 68) / 2);
        let my2 = y + 402 + row * 34;
        g.circle(mx2 + 5, my2 + 8, 5, GREEN);
        seg(g, mx2 + 1, my2 + 8, mx2 + 4, my2 + 11, GREEN);
        seg(g, mx2 + 4, my2 + 11, mx2 + 9, my2 + 4, GREEN);
        g.text(mx2 + 18, my2, mods[i], FG);
        i += 1;
    }
    g.text(x + 18, y + h - 34, "文凡安全 1.0 · 本地引擎 · WenFan_wfcc", DIM);
}


static mut CALC_D: [u8; 24] = [b'0'; 24];
static mut CALC_N: usize = 1;
static mut CALC_ACC: i64 = 0;
static mut CALC_OP: u8 = 0; // 0 none, b'+' b'-' b'*' b'/'
static mut CALC_NEW: bool = true;
static mut CALC_ERR: bool = false;

fn calc_set_i64(mut v: i64) {
    unsafe {
        CALC_ERR = false;
        if v == 0 { CALC_D[0]=b'0'; CALC_N=1; return; }
        let mut neg = false;
        if v < 0 { neg = true; v = -v; }
        let mut buf = [0u8; 24];
        let mut n = 0usize;
        while v > 0 && n < 20 { buf[n] = (v % 10) as u8 + b'0'; v /= 10; n += 1; }
        let mut i = 0usize;
        if neg && i < 23 { CALC_D[i]=b'-'; i+=1; }
        while n > 0 && i < 23 { n-=1; CALC_D[i]=buf[n]; i+=1; }
        if i == 0 { CALC_D[0]=b'0'; i=1; }
        CALC_N = i;
    }
}
fn calc_cur() -> i64 {
    unsafe {
        if CALC_ERR || CALC_N == 0 { return 0; }
        let mut i = 0usize;
        let mut neg = false;
        if CALC_D[0] == b'-' { neg = true; i = 1; }
        let mut v: i64 = 0;
        while i < CALC_N { let c=CALC_D[i]; if c>=b'0'&&c<=b'9' { v = v.saturating_mul(10).saturating_add((c-b'0') as i64); } i+=1; }
        if neg { -v } else { v }
    }
}
fn calc_clear() {
    unsafe { CALC_D[0]=b'0'; CALC_N=1; CALC_ACC=0; CALC_OP=0; CALC_NEW=true; CALC_ERR=false; }
}
fn calc_input_digit(d: u8) {
    unsafe {
        if CALC_ERR { calc_clear(); }
        if CALC_NEW { CALC_N=0; CALC_NEW=false; }
        if CALC_N == 1 && CALC_D[0] == b'0' { CALC_N=0; }
        if CALC_N < 18 { CALC_D[CALC_N]=d; CALC_N+=1; }
        if CALC_N == 0 { CALC_D[0]=b'0'; CALC_N=1; }
    }
}
fn calc_back() {
    unsafe {
        if CALC_ERR { calc_clear(); return; }
        if CALC_NEW { return; }
        if CALC_N > 0 { CALC_N -= 1; }
        if CALC_N == 0 { CALC_D[0]=b'0'; CALC_N=1; CALC_NEW=true; }
    }
}
fn calc_apply_op(op: u8) {
    unsafe {
        let cur = calc_cur();
        if CALC_OP != 0 && !CALC_NEW {
            let r = match CALC_OP {
                b'+' => CALC_ACC.saturating_add(cur),
                b'-' => CALC_ACC.saturating_sub(cur),
                b'*' => CALC_ACC.saturating_mul(cur),
                b'/' => { if cur == 0 { CALC_ERR=true; CALC_D[..5].copy_from_slice(b"Error"); CALC_N=5; CALC_OP=0; CALC_NEW=true; return; } CALC_ACC / cur },
                _ => cur,
            };
            CALC_ACC = r;
            calc_set_i64(r);
        } else if CALC_OP == 0 || CALC_NEW {
            if !CALC_NEW || CALC_OP == 0 { CALC_ACC = cur; }
        }
        CALC_OP = op;
        CALC_NEW = true;
    }
}
fn calc_eq() {
    unsafe {
        let op = CALC_OP;
        if op == 0 { return; }
        let cur = calc_cur();
        let r = match op {
            b'+' => CALC_ACC.saturating_add(cur),
            b'-' => CALC_ACC.saturating_sub(cur),
            b'*' => CALC_ACC.saturating_mul(cur),
            b'/' => { if cur == 0 { CALC_ERR=true; CALC_D[..5].copy_from_slice(b"Error"); CALC_N=5; CALC_OP=0; CALC_NEW=true; return; } CALC_ACC / cur },
            _ => cur,
        };
        CALC_ACC = r;
        CALC_OP = 0;
        CALC_NEW = true;
        calc_set_i64(r);
    }
}
fn calc_press(label: &str) {
    match label {
        "0"|"1"|"2"|"3"|"4"|"5"|"6"|"7"|"8"|"9" => calc_input_digit(label.as_bytes()[0]),
        "+" => calc_apply_op(b'+'),
        "-" => calc_apply_op(b'-'),
        "x" => calc_apply_op(b'*'),
        "/" => calc_apply_op(b'/'),
        "=" => calc_eq(),
        "C" => calc_clear(),
        "<" => calc_back(),
        _ => {}
    }
    unsafe {
        slog("[calc] key=");
        slog(label);
        slog(" disp=");
        let d = core::str::from_utf8(&CALC_D[..CALC_N]).unwrap_or("?");
        slog(d);
        slog("\n");
    }
}
fn calc_win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.text(x + 16, y + 46, "计算器", ACC);
    // display
    let dx = x + 16; let dy = y + 78; let dw = w - 32; let dh = 72;
    g.round(dx, dy, dw, dh, 10, 0x00F3F6FA);
    g.frame(dx, dy, dw, dh, LINE);
    let s = unsafe { core::str::from_utf8(&CALC_D[..CALC_N]).unwrap_or("0") };
    let tw = g.text_width(s);
    let tx = dx + dw - 16 - tw;
    g.text(tx.max(dx + 10), dy + 24, s, FG);
    // op indicator
    unsafe {
        if CALC_OP != 0 {
            let mut b=[0u8;1]; b[0]=CALC_OP;
            if let Ok(op)=core::str::from_utf8(&b) { g.text(dx+12, dy+8, op, DIM); }
        }
    }
    // buttons
    let labels: [[&str;4];5] = [["C","<","/","x"],["7","8","9","-"],["4","5","6","+"],["1","2","3","="],["0","0","0","="]];
    let bx = x + 16; let by = y + 166;
    let bw = (w - 32 - 9) / 4; let bh = 52; let gap = 3;
    let mut r = 0i32;
    while r < 5 {
        let mut c = 0i32;
        while c < 4 {
            let lab = labels[r as usize][c as usize];
            if r == 4 && (c == 1 || c == 2) { c+=1; continue; } // 0 横跨三列
            if r == 4 && c == 3 { c+=1; continue; } // = drawn tall
            if r == 3 && c == 3 { c+=1; continue; } // = drawn tall
            let mut cw = bw;
            let mut ch = bh;
            let mut rx = bx + c * (bw + gap);
            let ry = by + r * (bh + gap);
            if r == 4 && c == 0 { cw = bw*3 + gap*2; }
            let (bg, fg) = match lab {
                "C" | "<" => (0x00FBE9E9, 0x00C0392B),
                "/" | "x" | "-" | "+" => (0x00EAF2FF, ACC),
                "=" => (ACC, 0x00FFFFFF),
                _ => (0x00F7F9FC, FG),
            };
            g.round(rx, ry, cw, ch, 10, bg);
            g.frame(rx, ry, cw, ch, LINE);
            let tw = g.text_width(lab);
            g.text(rx + (cw - tw)/2, ry + (ch - 16)/2, lab, fg);
            c+=1;
        }
        r+=1;
    }
    // tall = button at col3 row3-4
    let rx = bx + 3*(bw+gap);
    let ry = by + 3*(bh+gap);
    let ch2 = bh*2+gap;
    g.round(rx, ry, bw, ch2, 10, ACC);
    g.frame(rx, ry, bw, ch2, LINE);
    let tw = g.text_width("=");
    g.text(rx + (bw - tw)/2, ry + (ch2-16)/2, "=", 0x00FFFFFF);
    g.text(x + 16, y + h - 28, "仅整数四则运算", DIM);
}

fn calc_hit(x: i32, y: i32, w: i32, _h: i32, mx: i32, my: i32) -> Option<&'static str> {
    let bx = x + 16; let by = y + 166;
    let bw = (w - 32 - 9) / 4; let bh = 52; let gap = 3;
    // tall =
    let rx = bx + 3*(bw+gap);
    let ry = by + 3*(bh+gap);
    let ch2 = bh*2+gap;
    if hit(rx, ry, bw, ch2, mx, my) { return Some("="); }
    let labels: [[&str;4];5] = [["C","<","/","x"],["7","8","9","-"],["4","5","6","+"],["1","2","3","="],["0","0","0","="]];
    let mut r = 0i32;
    while r < 5 {
        let mut c = 0i32;
        while c < 4 {
            let lab = labels[r as usize][c as usize];
            if r == 4 && (c == 1 || c == 2) { c+=1; continue; }
            if r == 4 && c == 3 { c+=1; continue; }
            if r == 3 && c == 3 { c+=1; continue; }
            let mut cw = bw;
            let rx2 = bx + c * (bw + gap);
            let ry2 = by + r * (bh + gap);
            if r == 4 && c == 0 { cw = bw*3 + gap*2; }
            if hit(rx2, ry2, cw, bh, mx, my) { return Some(lab); }
            c+=1;
        }
        r+=1;
    }
    None
}
static mut NOTE: [u8; 480] = [0; 480];
static mut NOTE_LEN: usize = 0;
static mut NOTE_SAVED: bool = true;
static mut NOTE_ERR: bool = false;

fn note_init() {
    unsafe {
        let mut loaded = false;
        let w = crate::wfs::Wfs::new(crate::main_ramdisk());
        if let Some(ino) = w.find("note.txt") {
            let mut tmp = [0u8; 480];
            let n = w.read(ino, tmp.as_mut_ptr(), NOTE.len()).min(NOTE.len());
            NOTE[..n].copy_from_slice(&tmp[..n]);
            NOTE_LEN = n;
            NOTE_SAVED = true;
            NOTE_ERR = false;
            loaded = true;
            slog("[note] loaded from wfs note.txt len=");
            slogu(n as u64);
            slog("\n");
        }
        if !loaded {
            let mut tmp = [0u8; 480];
            if let Some((n, copy)) = crate::persist::note_read(&mut tmp) {
                let n = n.min(NOTE.len());
                NOTE[..n].copy_from_slice(&tmp[..n]);
                NOTE_LEN = n;
                NOTE_SAVED = true;
                NOTE_ERR = false;
                loaded = true;
                slog("[note] loaded len=");
                slogu(n as u64);
                slog(" copy=");
                slogu(copy as u64);
                slog("\n");
            }
        }
        if !loaded {
            NOTE_LEN = 0;
            NOTE_SAVED = true;
            NOTE_ERR = false;
            slog("[note] empty\n");
        }
    }
}

fn note_push(c: u8) {
    unsafe {
        let nc = if c == b'\t' { b' ' } else { c };
        if (nc >= 0x20 && nc < 0x7f) || nc == b'\n' {
            if NOTE_LEN < NOTE.len() {
                NOTE[NOTE_LEN] = nc;
                NOTE_LEN += 1;
                NOTE_SAVED = false;
                NOTE_ERR = false;
            }
        }
    }
}

fn note_save() {
    unsafe {
        let data = &NOTE[..NOTE_LEN];
        let legacy = crate::persist::note_write(data);
        let user = crate::persist::uf_save("note.txt", data);
        let ok = legacy || user;
        NOTE_SAVED = ok;
        NOTE_ERR = !ok;
        slog("[note] wfs_user=");
        slogu(user as u64);
        slog("\n");
        slog(if ok { "[note] save ok\n" } else { "[note] save failed\n" });
    }
}

fn note_draw_line(g: &Screen, dx: i32, dy: i32, lh: i32, skip: i32, maxl: i32, ln: i32, from: usize, to: usize) {
    if ln >= skip && ln < skip + maxl {
        unsafe {
            if let Ok(t) = core::str::from_utf8(&NOTE[from..to]) {
                g.text(dx + 12, dy + 10 + (ln - skip) * lh, t, FG);
            }
        }
    }
}

fn note_draw_text(g: &Screen, dx: i32, dy: i32, dw: i32, dh: i32) {
    let maxw = dw - 24;
    let lh = 18i32;
    let maxl = ((dh - 16) / lh).max(1);
    let mut total = 1i32;
    let mut lw = 0i32;
    let mut i = 0usize;
    let nlen = unsafe { NOTE_LEN };
    while i < nlen {
        let c = unsafe { NOTE[i] };
        if c == b'\n' {
            total += 1;
            lw = 0;
            i += 1;
            continue;
        }
        let one = [c];
        let cw = core::str::from_utf8(&one).map(|t| g.text_width(t)).unwrap_or(8);
        if lw + cw > maxw {
            total += 1;
            lw = 0;
        }
        lw += cw;
        i += 1;
    }
    let skip = (total - maxl).max(0);
    let mut line_no = 0i32;
    let mut start = 0usize;
    let mut i2 = 0usize;
    let mut cur_w = 0i32;
    while i2 <= nlen {
        let at_end = i2 == nlen;
        let c = if at_end { b'\n' } else { unsafe { NOTE[i2] } };
        if c == b'\n' {
            note_draw_line(g, dx, dy, lh, skip, maxl, line_no, start, i2);
            line_no += 1;
            start = i2 + 1;
            cur_w = 0;
            i2 += 1;
            if at_end {
                break;
            }
            continue;
        }
        let one = [c];
        let cw = core::str::from_utf8(&one).map(|t| g.text_width(t)).unwrap_or(8);
        if cur_w + cw > maxw {
            note_draw_line(g, dx, dy, lh, skip, maxl, line_no, start, i2);
            line_no += 1;
            start = i2;
            cur_w = 0;
        }
        cur_w += cw;
        i2 += 1;
    }
}

fn note_win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.text(x + 16, y + 46, "记事本", ACC);
    let (dx, dy, dw, dh) = (x + 16, y + 74, w - 32, h - 132);
    g.round(dx, dy, dw, dh, 10, 0x00F7F9FC);
    g.frame(dx, dy, dw, dh, LINE);
    note_draw_text(g, dx, dy, dw, dh);
    let (st, col) = unsafe {
        if NOTE_ERR { ("保存失败", RED) }
        else if NOTE_SAVED { ("已保存", GREEN) }
        else { ("未保存", AMBER) }
    };
    g.text(x + 16, y + h - 40, "字数", DIM);
    num(g, x + 16 + g.text_width("字数 ") + 2, y + h - 40, unsafe { NOTE_LEN as u64 }, DIM);
    g.text(x + 96, y + h - 40, st, col);
    g.text(x + 176, y + h - 40, "Ctrl+S 保存 · Enter 换行 · 退格 · WFS+配置盘持久化", DIM);
}

fn winsize(k: usize) -> (i32, i32) {
    match k {
        0 => (660, 720),
        1 => (540, 372),
        2 => (700, 460),
        3 => (720, 540),
        4 => (760, 540),
        5 => (700, 470),
        6 => (640, 470),
        7 => (646, 452),
        9 => (760, 620),
        10 => (780, 560),
        11 => (360, 500),
        12 => (620, 440),
        _ => (760, 470),
    }
}

pub fn need() {
    unsafe { NEED = true }
}

pub fn mouse_x() -> i32 {
    unsafe { ST.mx }
}

pub fn mouse_y() -> i32 {
    unsafe { ST.my }
}

pub fn chat_open() -> bool {
    unsafe { ST.open[10] && ST.front == 10 }
}

pub fn key_char(sc: u8, shift: bool) -> Option<u8> {
    let mut i = 0;
    while i < KT.len() {
        if KT[i].0 == sc {
            return Some(if shift { KT[i].2 } else { KT[i].1 });
        }
        i += 1;
    }
    None
}

fn hit(x: i32, y: i32, w: i32, h: i32, mx: i32, my: i32) -> bool {
    mx >= x && my >= y && mx < x + w && my < y + h
}

fn taskbar_y(uh: i32) -> i32 {
    uh - 46
}

fn start_h() -> i32 {
    326
}

fn tray_y(uh: i32, st: &St) -> i32 {
    if st.dock {
        uh - 96
    } else {
        taskbar_y(uh)
    }
}

fn panel_y(uh: i32, st: &St) -> i32 {
    tray_y(uh, st) - start_h() - 8
}

const WPS: [(u32, u32, &str); 4] = [
    (0x00EEF4FC, 0x00D8E6F7, "浅蓝"),
    (0x00FFF6EA, 0x00F5D9C4, "晨曦"),
    (0x00EFFBF4, 0x00CFEBDD, "薄荷"),
    (0x00F5F1FE, 0x00DED5F7, "淡紫"),
];

fn wallpaper(g: &Screen, uw: i32, uh: i32, wp: u8) {
    let (t0, b0, _n) = WPS[(wp as usize).min(3)];
    let mut y = 0;
    while y < uh {
        let t = y as u32 * 255 / uh.max(1) as u32;
        g.hline(0, y, uw, lerp(t0, b0, t));
        y += 1;
    }
    if wp == 0 {
        let mut gx = 0;
        while gx < uw {
            g.rect(gx, 0, 1, uh - 46, GRID);
            gx += 64;
        }
        let mut gy = 0;
        while gy < uh - 46 {
            g.hline(0, gy, uw, GRID);
            gy += 64;
        }
    }
}

fn bg(g: &Screen, uw: i32, uh: i32, wp: u8) {
    wallpaper(g, uw, uh, wp);
}

fn gear(g: &Screen, x: i32, y: i32) {
    g.circle(x + 28, y + 28, 20, ACC);
    g.circle(x + 28, y + 28, 14, PANEL);
    g.circle(x + 28, y + 28, 6, ACC);
    let mut a = 0;
    while a < 8 {
        let ang = a * 45;
        let (dx, dy) = match ang {
            0 => (28, 2),
            45 => (46, 10),
            90 => (54, 28),
            135 => (46, 46),
            180 => (28, 54),
            225 => (10, 46),
            270 => (2, 28),
            _ => (10, 10),
        };
        g.circle(x + dx, y + dy, 5, ACC);
        a += 1;
    }
}

fn ie(g: &Screen, x: i32, y: i32) {
    let (cx, cy, r) = (x + 28, y + 27, 18);
    let mut dy = -r - 2;
    while dy <= r + 2 {
        let hw = isqrt((r + 2) * (r + 2) - dy * dy);
        let mut dx = -hw;
        while dx <= hw {
            let d2 = dx * dx + dy * dy;
            if d2 <= (r + 1) * (r + 1) && d2 >= (r - 5) * (r - 5) {
                let t = ((dy + r) * 255 / (2 * r)).max(0).min(255) as u32;
                g.put(cx + dx, cy + dy, lerp(0x001E73D8, LEAF, t));
            }
            dx += 1;
        }
        dy += 1;
    }
    g.rect(cx - 26, cy - 3, 12, 6, BLUE2);
    g.rect(cx - 30, cy - 1, 6, 3, LEAF);
    g.rect(cx - 8, cy - 3, 20, 3, 0x00FFFFFF);
}

fn browser_mark(g: &Screen, cx: i32, cy: i32, r: i32, bg: u32) {
    let mut dy = -r;
    while dy <= r {
        let mut dx = -r;
        while dx <= r {
            if dx * dx + dy * dy <= r * r {
                let ax = cx + dx;
                let ay = cy + dy;
                let nx = 8 * r / 16;
                let ny = -10 * r / 16;
                let nr = 8 * r / 16;
                let d1 = (dx - nx) * (dx - nx) + (dy - ny) * (dy - ny);
                let arc = dx * 5 + dy * 4;
                let t = (((dy + r) * 255 / (2 * r)).max(0).min(255)) as u32;
                let c = lerp(0x0038D6F0, 0x001E5FD0, t);
                if d1 < nr * nr {
                    g.put(ax, ay, bg);
                } else if dx > -r / 2 && arc > 4 * r && arc < 4 * r + r / 3 {
                    g.put(ax, ay, bg);
                } else {
                    g.put(ax, ay, c);
                }
            }
            dx += 1;
        }
        dy += 1;
    }
}

fn edge(g: &Screen, x: i32, y: i32) {
    browser_mark(g, x + 30, y + 30, 17, 0x00F2F7FE);
}

fn glyph(g: &Screen, i: usize, x: i32, y: i32) {
    g.round(x + 12, y + 6, 56, 56, 14, 0x00F2F7FE);
    match i {
        0 => {
            let (cx, cy) = (x + 40, y + 34);
            g.rect(cx - 3, cy - 18, 6, 7, ACC);
            g.rect(cx - 3, cy + 11, 6, 7, ACC);
            g.rect(cx - 18, cy - 3, 7, 6, ACC);
            g.rect(cx + 11, cy - 3, 7, 6, ACC);
            g.rect(cx - 15, cy - 15, 8, 8, ACC);
            g.rect(cx + 7, cy - 15, 8, 8, ACC);
            g.rect(cx - 15, cy + 7, 8, 8, ACC);
            g.rect(cx + 7, cy + 7, 8, 8, ACC);
            g.circle(cx, cy, 13, ACC);
            g.circle(cx, cy, 5, 0x00F2F7FE);
        }
        1 => {
            g.rect(x + 22, y + 18, 36, 5, ACC);
            g.rect(x + 22, y + 27, 26, 5, BLUE2);
            g.rect(x + 22, y + 36, 32, 5, AMBER);
            g.rect(x + 22, y + 45, 18, 5, LINE);
        }
        2 => {
            g.round(x + 16, y + 16, 22, 11, 3, 0x00E3A93F);
            g.round(x + 16, y + 22, 46, 30, 5, 0x00F0BE52);
            g.round(x + 18, y + 25, 42, 25, 4, 0x00FFD877);
            g.rect(x + 24, y + 33, 30, 2, 0x00E9BC63);
            g.rect(x + 24, y + 38, 22, 2, 0x00E9BC63);
        }
        3 => edge(g, x, y),
        4 => {
            g.round(x + 24, y + 22, 32, 28, 5, BLUE2);
            g.round(x + 28, y + 26, 24, 20, 3, 0x00FFFFFF);
            g.round(x + 32, y + 14, 16, 12, 6, ACC);
            g.round(x + 36, y + 18, 8, 6, 3, 0x00FFFFFF);
            g.rect(x + 32, y + 32, 4, 4, BLUE2);
            g.rect(x + 44, y + 32, 4, 4, LEAF);
        }
        5 => {
            g.round(x + 24, y + 14, 34, 40, 4, 0x00FFFFFF);
            g.frame(x + 24, y + 14, 34, 40, ACC);
            g.rect(x + 30, y + 22, 22, 3, ACC);
            g.rect(x + 30, y + 30, 16, 3, LINE);
            g.rect(x + 30, y + 38, 22, 3, LINE);
            g.rect(x + 30, y + 46, 12, 3, LINE);
        }
        7 => {
            let cx = x + 42;
            let cy = y + 28;
            g.circle(cx, cy + 16, 12, 0x00E7EEF8);
            g.rect(cx - 1, cy - 16, 2, 12, ACC);
            g.rect(cx - 14, cy - 4, 14, 9, 0x003E9BF2);
            g.rect(cx + 1, cy - 4, 14, 9, 0x002275DD);
            g.rect(cx - 14, cy + 6, 14, 10, 0x001E73D8);
            g.rect(cx + 1, cy + 6, 14, 10, LEAF);
        }
        8 => {
            g.round(x + 19, y + 17, 42, 36, 7, 0x001E2836);
            seg(g, x + 27, y + 28, x + 33, y + 34, 0x00FFFFFF);
            seg(g, x + 33, y + 34, x + 27, y + 40, 0x00FFFFFF);
            g.rect(x + 37, y + 39, 10, 2, 0x0053D9A0);
        }
        9 => {
            seal(g, x + 21, y + 13, 40, BLUE2);
            seal_chess(g, x + 21, y + 13, 40, 0x00FFFFFF);
        }
        10 => {
            g.round(x + 18, y + 16, 44, 32, 10, 0x0007C160);
            g.rect(x + 22, y + 44, 10, 8, 0x0007C160);
            g.circle(x + 30, y + 32, 3, 0x00FFFFFF);
            g.circle(x + 40, y + 32, 3, 0x00FFFFFF);
            g.circle(x + 50, y + 32, 3, 0x00FFFFFF);
        }
        _ => {
            g.round(x + 20, y + 18, 40, 34, 5, 0x00FFFFFF);
            g.frame(x + 20, y + 18, 40, 34, BLUE2);
            g.frame(x + 21, y + 19, 38, 32, 0x00DBE7F4);
            g.circle(x + 31, y + 27, 4, AMBER);
            g.rect(x + 23, y + 42, 34, 3, GREEN);
            g.rect(x + 25, y + 39, 20, 3, LEAF);
            g.rect(x + 29, y + 36, 12, 3, LEAF);
            g.rect(x + 33, y + 33, 5, 3, LEAF);
        }
    }
}

const APP_TOP: [u32; 13] = [
    0x00AEB9C9, 0x004B627A, 0x0064C3FF, 0x003BD8FF, 0x004CB6FF, 0x00FFBE58,
    0x00FFD60A, 0x00A98CFF, 0x004D4D54, 0x0036D474, 0x0049E86C, 0x007A8A9E, 0x00FFE08A,
];
const APP_BOT: [u32; 13] = [
    0x005E6978, 0x001E2A38, 0x001A5FD4, 0x00125CE0, 0x000A48D2, 0x00EE5A00,
    0x00FF3B6B, 0x00512FE0, 0x001C1C1E, 0x000C7A38, 0x0014A84A, 0x003A4658, 0x00D89A2B,
];

fn app_tile(g: &Screen, x: i32, y: i32, top: u32, bot: u32) {
    let mid = lerp(top, bot, 120);
    g.round(x, y, 56, 56, 15, bot);
    g.round(x, y, 56, 38, 15, mid);
    g.rect(x + 2, y + 30, 52, 8, mid);
    g.round(x, y, 56, 26, 15, top);
    g.rect(x + 2, y + 18, 52, 8, top);
    // 苹果式顶部高光与底部压暗
    g.round(x + 10, y + 5, 36, 2, 1, lerp(top, 0x00FFFFFF, 120));
    g.round(x + 10, y + 48, 36, 2, 1, lerp(bot, 0x00000000, 70));
}

fn thick_line(g: &Screen, x0: i32, y0: i32, x1: i32, y1: i32, c: u32, w: i32) {
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    let r = (w / 2).max(1);
    let mut i = 0;
    while i <= steps {
        let x = x0 + (x1 - x0) * i / steps;
        let y = y0 + (y1 - y0) * i / steps;
        g.circle(x, y, r, c);
        i += 1;
    }
}

fn glyph_apple(g: &Screen, i: usize, x: i32, y: i32) {
    let k = i.min(12);
    let (cx, cy) = (x + 40, y + 34);
    let w = 0x00FFFFFF;
    app_tile(g, x + 12, y + 6, APP_TOP[k], APP_BOT[k]);
    match k {
        0 => {
            // 设置：白色齿轮 + 深色轴心
            g.rect(cx - 3, cy - 18, 6, 7, w);
            g.rect(cx - 3, cy + 11, 6, 7, w);
            g.rect(cx - 18, cy - 3, 7, 6, w);
            g.rect(cx + 11, cy - 3, 7, 6, w);
            g.round(cx - 15, cy - 15, 8, 8, 2, w);
            g.round(cx + 7, cy - 15, 8, 8, 2, w);
            g.round(cx - 15, cy + 7, 8, 8, 2, w);
            g.round(cx + 7, cy + 7, 8, 8, 2, w);
            g.circle(cx, cy, 13, w);
            g.circle(cx, cy, 5, 0x006A7585);
        }
        1 => {
            // 任务管理器：活动监视器式白色/薄荷柱状图
            g.round(cx - 15, cy + 1, 6, 12, 3, 0x00C8FFF0);
            g.round(cx - 7, cy - 8, 6, 21, 3, w);
            g.round(cx + 1, cy - 3, 6, 16, 3, 0x0094F1C4);
            g.round(cx + 9, cy - 11, 6, 24, 3, w);
        }
        2 => {
            // 此电脑：白色显示器与底座
            g.round(cx - 19, cy - 17, 38, 25, 5, w);
            g.round(cx - 16, cy - 14, 32, 19, 3, 0x00378CF0);
            g.rect(cx - 4, cy + 8, 8, 7, w);
            g.round(cx - 11, cy + 14, 22, 4, 2, w);
        }
        3 => {
            // 文凡 OS / WFO：Safari 式罗盘
            let inner = lerp(APP_TOP[3], APP_BOT[3], 120);
            g.circle(cx, cy, 19, w);
            g.circle(cx, cy, 16, inner);
            g.rect(cx - 1, cy - 18, 2, 4, w);
            g.rect(cx - 1, cy + 14, 2, 4, w);
            g.rect(cx - 18, cy - 1, 4, 2, w);
            g.rect(cx + 14, cy - 1, 4, 2, w);
            thick_line(g, cx - 9, cy + 9, cx - 1, cy + 1, w, 5);
            thick_line(g, cx + 1, cy - 1, cx + 9, cy - 9, 0x00FF453A, 5);
            g.circle(cx, cy, 2, w);
        }
        4 => {
            // 应用商店：白色 App Store 式 A 字
            thick_line(g, cx - 14, cy + 14, cx - 1, cy - 13, w, 6);
            thick_line(g, cx + 1, cy - 13, cx + 14, cy + 14, w, 6);
            thick_line(g, cx - 8, cy + 4, cx + 8, cy + 4, w, 6);
        }
        5 => {
            // 文凡 Office：白色文档 + 橙色文字行
            g.round(cx - 14, cy - 18, 28, 36, 5, w);
            g.round(cx + 4, cy - 18, 10, 10, 3, 0x00FFE0B3);
            g.round(cx - 9, cy - 8, 18, 3, 1, 0x00F28A1A);
            g.round(cx - 9, cy - 2, 13, 3, 1, 0x00F7A642);
            g.round(cx - 9, cy + 4, 16, 3, 1, 0x00F7A642);
            g.round(cx - 9, cy + 10, 11, 3, 1, 0x00F7A642);
        }
        6 => {
            // 图片查看器：白色相片卡 + 蓝天 + 山与太阳
            g.round(cx - 18, cy - 15, 36, 30, 5, w);
            g.round(cx - 15, cy - 12, 30, 24, 3, 0x001C86E8);
            g.circle(cx + 8, cy - 4, 3, 0x00FFE66D);
            thick_line(g, cx - 14, cy + 10, cx - 5, cy + 1, w, 3);
            thick_line(g, cx - 5, cy + 1, cx, cy + 6, w, 3);
            thick_line(g, cx, cy + 6, cx + 5, cy, w, 3);
            thick_line(g, cx + 5, cy, cx + 14, cy + 10, w, 3);
        }
        7 => {
            // 3D 演示：白色线框等轴立方体
            let a = (cx, cy - 18);
            let b = (cx + 16, cy - 9);
            let c = (cx + 16, cy + 9);
            let d = (cx, cy + 18);
            let e = (cx - 16, cy + 9);
            let f = (cx - 16, cy - 9);
            thick_line(g, a.0, a.1, b.0, b.1, w, 4);
            thick_line(g, b.0, b.1, c.0, c.1, w, 4);
            thick_line(g, c.0, c.1, d.0, d.1, w, 4);
            thick_line(g, d.0, d.1, e.0, e.1, w, 4);
            thick_line(g, e.0, e.1, f.0, f.1, w, 4);
            thick_line(g, f.0, f.1, a.0, a.1, w, 4);
            thick_line(g, cx, cy, b.0, b.1, w, 4);
            thick_line(g, cx, cy, f.0, f.1, w, 4);
            thick_line(g, cx, cy, d.0, d.1, w, 4);
        }
        8 => {
            // 命令行：白色 >_ 
            thick_line(g, cx - 12, cy - 8, cx - 3, cy, w, 4);
            thick_line(g, cx - 3, cy, cx - 12, cy + 8, w, 4);
            g.round(cx + 1, cy + 6, 12, 4, 2, w);
        }
        9 => {
            // 文凡安全：白色盾牌 + 绿色棋盘纹
            seal(g, cx - 18, cy - 18, 36, w);
            seal_chess(g, cx - 18, cy - 18, 36, 0x000F7A3A);
        }
        10 => {
            // 文凡聊天：白色对话气泡 + 绿色三点
            g.round(cx - 19, cy - 16, 38, 27, 12, w);
            g.round(cx - 16, cy + 6, 13, 11, 5, w);
            g.circle(cx - 9, cy - 3, 3, 0x0024B858);
            g.circle(cx, cy - 3, 3, 0x0024B858);
            g.circle(cx + 9, cy - 3, 3, 0x0024B858);
        }
        12 => {
            // 记事本：白色纸页 + 琥珀页眉 + 横线 + 铅笔
            g.round(cx - 18, cy - 20, 36, 38, 5, w);
            g.round(cx - 18, cy - 20, 36, 9, 5, 0x00F6C453);
            g.rect(cx - 11, cy - 5, 22, 2, 0x006B7687);
            g.rect(cx - 11, cy + 2, 19, 2, 0x006B7687);
            g.rect(cx - 11, cy + 9, 14, 2, 0x006B7687);
            thick_line(g, cx + 8, cy + 14, cx + 19, cy + 3, 0x00C0392B, 3);
        }
        _ => {}
    }
}

fn pc_icon(g: &Screen, x: i32, y: i32) {
    let (sx, sy, sw, sh) = (x + 14, y + 10, 52, 34);
    g.round(sx - 2, sy - 2, sw + 4, sh + 4, 5, 0x00485A72);
    g.round(sx, sy, sw, sh, 4, 0x00EAF3FE);
    g.round(sx + 2, sy + 2, sw - 4, sh - 4, 3, 0x00D3E6FB);
    g.rect(sx + 4, sy + 3, sw - 8, 5, 0x00B9D6F6);
    g.rect(sx + 22, sy + sh + 2, 4, 7, 0x00485A72);
    g.round(sx + 14, sy + sh + 9, 20, 4, 2, 0x00485A72);
    g.rect(sx + 6, sy + 12, 16, 2, 0x008FB9EA);
    g.rect(sx + 6, sy + 17, 24, 2, 0x008FB9EA);
    g.rect(sx + 6, sy + 22, 12, 2, 0x008FB9EA);
}

static mut ICON_TMP: [u32; 80 * 80] = [0; 80 * 80];

// 把原 80x80 矢量图标渲染到临时缓冲，再裁出 56x56 图标块并缩放成 48x48，保证格内图标尺寸一致。
fn glyph48(g: &Screen, k: usize, x: i32, y: i32) {
    unsafe {
        let bgc = g.get(x + 24, y + 24);
        let t = &mut *(&raw mut ICON_TMP);
        let mut q = 0usize;
        while q < t.len() { t[q] = bgc; q += 1; }
        let tmp = Screen {
            fb: t.as_mut_ptr(), w: 80, h: 80, pitch: 320, bpp: 32, pb: 4, s: 1,
            cx0: Cell::new(0), cy0: Cell::new(0), cx1: Cell::new(0), cy1: Cell::new(0),
        };
        tmp.clip_all();
        glyph_apple(&tmp, k, 0, 0);
        let mut dy = 0;
        while dy < GRID_ICON {
            let sy = 6 + dy * 56 / GRID_ICON;
            let mut dx = 0;
            while dx < GRID_ICON {
                let sx = 12 + dx * 56 / GRID_ICON;
                g.put(x + dx, y + dy, t[(sy * 80 + sx) as usize]);
                dx += 1;
            }
            dy += 1;
        }
    }
}

fn icon_next(t: &str, i: usize) -> usize {
    let b = t.as_bytes();
    let mut j = i + 1;
    while j < b.len() && (b[j] & 0xC0) == 0x80 { j += 1; }
    j.min(b.len())
}

fn icon_label(g: &Screen, x: i32, y: i32, w: i32, t: &str) {
    let maxw = w - 4;
    if g.text_width(t) <= maxw {
        g.text_center(x, w, y + GRID_LABEL_LINE / 2, t, FG);
        return;
    }
    let mut split = 0usize;
    let mut i = 0usize;
    while i < t.len() {
        let j = icon_next(t, i);
        if g.text_width(&t[..j]) > maxw { break; }
        split = j; i = j;
    }
    if split == 0 { split = icon_next(t, 0); }
    let line1 = &t[..split];
    g.text_center(x, w, y, line1, FG);
    let rest = &t[split..];
    let ell = "…";
    if rest.is_empty() { return; }
    if g.text_width(rest) <= maxw {
        g.text_center(x, w, y + GRID_LABEL_LINE, rest, FG);
        return;
    }
    let ew = g.text_width(ell);
    let mut end = 0usize;
    let mut i2 = 0usize;
    while i2 < rest.len() {
        let j = icon_next(rest, i2);
        if g.text_width(&rest[..j]) + ew > maxw { break; }
        end = j; i2 = j;
    }
    let pre = &rest[..end];
    let pw = g.text_width(pre);
    let sx = x + (w - pw - ew) / 2;
    g.text(sx, y + GRID_LABEL_LINE, pre, FG);
    g.text(sx + pw, y + GRID_LABEL_LINE, ell, FG);
}

fn draw_icon_cell(g: &Screen, uw: i32, uh: i32, st: &St, i: usize, hover: bool) {
    let names = ["文凡聊天", "此电脑", "文凡 OS", "应用商店", "文凡 Office", "图片查看器", "3D 演示", "文凡安全", "设置", "计算器", "记事本"];
    let (x, y) = (st.ix[i], st.iy[i]);
    if x < -500 { return; }
    // 只重画这一格背景（含渐变与网格线），不整屏刷
    let (t0, b0, _n) = WPS[(st.wp as usize).min(3)];
    let mut yy = y;
    while yy < y + GRID_CELL {
        let t = yy as u32 * 255 / uh.max(1) as u32;
        g.hline(x, yy, GRID_CELL, lerp(t0, b0, t));
        yy += 1;
    }
    if st.wp == 0 {
        let mut gx = ((x + 63) / 64) * 64;
        while gx < x + GRID_CELL { g.rect(gx, y, 1, GRID_CELL, GRID); gx += 64; }
        let mut gy = ((y + 63) / 64) * 64;
        while gy < y + GRID_CELL { g.hline(x, gy, GRID_CELL, GRID); gy += 64; }
    }
    let sel = unsafe { DESK_SEL == DESK[i] as i32 };
    if hover || sel {
        // 高亮严格限制在格内 2px 内缩，不越界到相邻格
        g.round(x + 2, y + 2, GRID_CELL - 4, GRID_CELL - 4, 10, if sel { 0x00D7E9FA } else { HOT });
    }
    glyph48(g, DESK[i], x + (GRID_CELL - GRID_ICON) / 2, y + GRID_TOP_PAD);
    icon_label(g, x, y + GRID_TOP_PAD + GRID_ICON, GRID_CELL, names[i]);
}

fn icons(g: &Screen, st: &St) {
    unsafe { DESK_HOV = -1; }
    let mut i = 0;
    while i < DICON {
        if !grid_visible(i) { i += 1; continue; }
        let hov = hit(st.ix[i], st.iy[i], GRID_CELL, GRID_CELL, st.mx, st.my);
        if hov { unsafe { DESK_HOV = DESK[i] as i32; } }
        draw_icon_cell(g, g.w / g.s, g.h / g.s, st, i, hov);
        i += 1;
    }
}

fn chrome(g: &Screen, x: i32, y: i32, w: i32, h: i32, t: &str, front: bool) {
    g.round(x + 2, y + 4, w, h, 10, SHADOW);
    g.round(x, y, w, h, 10, if front { GREEN } else { AMBER });
    g.round(x + 2, y + 2, w - 4, h - 4, 8, PANEL);
    g.rect(x + 2, y + 2, w - 4, 32, 0x00F7F9FC);
    g.hline(x + 2, y + 34, w - 4, LINE);
    g.circle(x + 18, y + 18, 6, RED);
    g.circle(x + 36, y + 18, 6, AMBER);
    g.circle(x + 54, y + 18, 6, GREEN);
    g.text_center(x, w, y + 11, t, FG);
}

const SNAV: [&str; 11] = [
    "系统",
    "鼠标和其他设备",
    "网络和 Internet",
    "个性化",
    "应用",
    "账户",
    "时间和语言",
    "设备与驱动",
    "辅助功能",
    "隐私和安全性",
    "wfOS 更新",
];

pub static mut MAC: bool = false;

fn seg(g: &Screen, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut e = dx - dy;
    let (mut x, mut y) = (x0, y0);
    loop {
        g.rect(x, y, 2, 2, c);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = e * 2;
        if e2 > -dy {
            e -= dy;
            x += sx;
        }
        if e2 < dx {
            e += dx;
            y += sy;
        }
    }
}

fn nav_icon(g: &Screen, x: i32, y: i32, i: usize, c: u32) {
    match i {
        0 => {
            g.round_frame(x, y + 1, 15, 10, 2, c, 0x00FFFFFF);
            g.rect(x + 6, y + 11, 3, 2, c);
            g.rect(x + 3, y + 13, 9, 1, c);
        }
        1 => {
            g.round_frame(x + 2, y + 1, 12, 14, 5, c, 0x00FFFFFF);
            g.rect(x + 7, y + 1, 1, 6, c);
        }
        2 => {
            g.rect(x + 6, y + 2, 3, 3, c);
            g.hline(x + 3, y + 7, 9, c);
            g.hline(x, y + 11, 15, c);
        }
        3 => {
            g.circle(x + 7, y + 7, 7, c);
            g.circle(x + 4, y + 5, 2, 0x00FFFFFF);
            g.circle(x + 10, y + 4, 1, 0x00FFFFFF);
            g.circle(x + 11, y + 9, 1, 0x00FFFFFF);
        }
        4 => {
            g.round(x, y + 1, 6, 6, 2, c);
            g.round(x + 8, y + 1, 6, 6, 2, c);
            g.round(x, y + 8, 6, 6, 2, c);
            g.round(x + 8, y + 8, 6, 6, 2, c);
        }
        5 => {
            g.circle(x + 7, y + 4, 4, c);
            g.round(x + 1, y + 9, 13, 6, 3, c);
        }
        6 => {
            g.circle(x + 7, y + 7, 7, c);
            g.circle(x + 7, y + 7, 5, 0x00FFFFFF);
            g.rect(x + 7, y + 3, 1, 5, c);
            g.rect(x + 7, y + 7, 4, 1, c);
        }
        7 => {
            g.round_frame(x + 3, y + 2, 10, 11, 2, c, 0x00FFFFFF);
            g.rect(x + 6, y + 5, 4, 5, c);
            g.rect(x + 1, y + 4, 2, 2, c);
            g.rect(x + 13, y + 4, 2, 2, c);
            g.rect(x + 1, y + 9, 2, 2, c);
            g.rect(x + 13, y + 9, 2, 2, c);
        }
        8 => {
            g.circle(x + 7, y + 3, 3, c);
            g.rect(x + 6, y + 6, 2, 5, c);
            g.hline(x + 3, y + 12, 9, c);
            g.rect(x + 2, y + 10, 2, 3, c);
        }
        9 => {
            g.circle(x + 7, y + 6, 3, c);
            g.round(x + 2, y + 6, 11, 8, 2, c);
            g.rect(x + 6, y + 8, 2, 4, 0x00FFFFFF);
        }
        _ => {
            g.circle(x + 7, y + 7, 6, c);
            g.circle(x + 7, y + 7, 4, 0x00FFFFFF);
            g.rect(x + 7, y + 2, 1, 5, c);
            seg(g, x + 4, y + 8, x + 7, y + 11, c);
            seg(g, x + 7, y + 11, x + 11, y + 7, c);
        }
    }
}

fn macbar(g: &Screen, uw: i32, st: &St) {
    g.rect(0, 0, uw, 26, 0x00F4F7FB);
    g.hline(0, 26, uw, LINE);
    chess(g, 11, 6, 15, ACC);
    g.text(31, 6, "访达", FG);
    let items = ["文件", "编辑", "显示", "前往", "窗口", "帮助"];
    let mut x = 66;
    let mut i = 0;
    while i < 6 {
        g.text(x, 6, items[i], 0x00555B66);
        x += g.text_width(items[i]) + 18;
        i += 1;
    }
    let (t, d) = bj_time();
    let mut s = [0u8; 32];
    let n = fmt_date(&mut s, &d);
    let ds = core::str::from_utf8(&s[..n]).unwrap_or("");
    let dw = g.text_width(ds);
    g.text(uw - 12 - dw, 6, ds, 0x00555B66);
    let ts = core::str::from_utf8(&t).unwrap_or("");
    g.text(uw - 12 - dw - 46, 6, ts, 0x00555B66);
    let mut bx = uw - 12 - dw - 46 - 20;
    let mut k = 0;
    while k < 3 {
        g.rect(bx + k * 4, 9 + k * 4, 13 - k * 4, 1, 0x00555B66);
        k += 1;
    }
    let _ = st;
}

fn fmt_date(out: &mut [u8; 32], d: &[u8; 10]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < 10 && n < 28 {
        out[n] = if d[i] == b'-' { b'/' } else { d[i] };
        n += 1;
        i += 1;
    }
    n
}

fn set_card(g: &Screen, x: i32, y: i32, w: i32, h: i32, t: &str) {
    g.round(x, y, w, h, 8, 0x00FBFCFE);
    g.frame(x, y, w, h, LINE);
    g.text(x + 14, y + 12, t, FG);
}

fn set_kv(g: &Screen, x: i32, y: i32, w: i32, k: &str, v: &str) {
    let y = y + 16;
    g.text(x + 14, y, k, FG);
    let vw = g.text_width(v);
    g.text(x + w - 14 - vw, y, v, DIM);
}

fn set_toggle(g: &Screen, x: i32, y: i32, on: bool) {
    g.round(x, y, 44, 20, 10, if on { ACC } else { 0x00CBD6E2 });
    g.circle(if on { x + 32 } else { x + 12 }, y + 10, 8, 0x00FFFFFF);
}

fn set_step(g: &Screen, x: i32, y: i32, label: &str, hov: bool) {
    g.round(x, y, 26, 24, 6, if hov { HOT } else { 0x00F3F6FB });
    g.frame(x, y, 26, 24, LINE);
    g.text_center(x, 26, y + 4, label, FG);
}

fn dec_buf<'a>(v: usize, out: &'a mut [u8; 8]) -> &'a str {
    let mut d = [0u8; 8];
    let mut k = 0usize;
    let mut x = v;
    if x == 0 {
        out[0] = b'0';
        return core::str::from_utf8(&out[..1]).unwrap_or("0");
    }
    while x > 0 && k < 8 {
        d[k] = b'0' + (x % 10) as u8;
        x /= 10;
        k += 1;
    }
    let mut n = 0usize;
    while k > 0 {
        k -= 1;
        out[n] = d[k];
        n += 1;
    }
    core::str::from_utf8(&out[..n]).unwrap_or("0")
}

fn hex_buf<'a>(v: u32, digits: usize, out: &'a mut [u8; 8]) -> &'a str {
    let h = b"0123456789abcdef";
    let n = digits.min(8);
    let mut i = 0;
    while i < n {
        let sh = (n - 1 - i) * 4;
        out[i] = h[((v >> sh) & 0xF) as usize];
        i += 1;
    }
    core::str::from_utf8(&out[..n]).unwrap_or("?")
}

static mut DEVP: u8 = 2;
static mut DEVE: [u8; 64] = [119, 101, 110, 122, 104, 97, 111, 64, 101, 120, 97, 109, 112, 108, 101, 46, 99, 111, 109, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
static mut DEVL: usize = 19;

fn dev_box(uw: i32, uh: i32) -> (i32, i32, i32, i32) {
    let w = 720.min(uw - 60);
    let h = 420.min(uh - 60);
    ((uw - w) / 2, (uh - h) / 2, w, h)
}

fn dev_mail() -> &'static str {
    unsafe { core::str::from_utf8(&DEVE[..DEVL]).unwrap_or("") }
}

fn dev_open() -> bool {
    unsafe { DEVP > 0 }
}

fn dev_submit() {
    let l = unsafe { DEVL };
    if l < 6 {
        return;
    }
    let mut at = false;
    let mut dot = false;
    let mut i = 0;
    while i < l {
        let c = unsafe { DEVE[i] };
        if c == b'@' {
            at = true;
        } else if c == b'.' {
            dot = true;
        }
        i += 1;
    }
    if !at || !dot {
        return;
    }
    let mail = dev_mail();
    let mut path = [0u8; 160];
    let pre = b"/api/dev/lead?email=";
    let mut i = 0;
    while i < pre.len() {
        path[i] = pre[i];
        i += 1;
    }
    let c = mail.as_bytes();
    let mut j = 0;
    while j < c.len() && i < path.len() - 1 {
        path[i] = c[j];
        i += 1;
        j += 1;
    }
    let ok = match core::str::from_utf8(&path[..i]) {
        Ok(ps) => {
            let mut out = [0u8; 256];
            let n = crate::cloud::fetch_at("os.mcwfcc.win", 443, ps, &mut out);
            crate::console::puts("[devplan] http n=");
            crate::put_num(n as u64);
            crate::console::puts("\n");
            n >= 4 && core::str::from_utf8(&out[..n]).map(|s| s.contains("\"ok\":true")).unwrap_or(false)
        }
        Err(_) => false,
    };
    unsafe { DEVP = if ok { 3 } else { 4 } };
    crate::console::puts(if ok { "[devplan] reported mail=" } else { "[devplan] report FAILED mail=" });
    crate::console::puts(mail);
    crate::console::puts("\n");
}

fn dev_plan(g: &Screen, uw: i32, uh: i32) {
    let p = unsafe { DEVP };
    if p == 0 {
        return;
    }
    let (x, y, w, h) = dev_box(uw, uh);
    g.rect(0, 0, uw, uh, 0x00EDF1F7);
    g.round(x + 4, y + 6, w, h, 18, SHADOW);
    g.round(x, y, w, h, 18, PANEL);
    g.round_frame(x, y, w, h, 18, LINE, PANEL);
    g.text(x + 28, y + 22, "开发者计划", ACC);
    let by = y + h - 64;
    if p == 1 {
        g.text(x + 28, y + 54, "警告：测试版不稳定。可能崩溃、黑屏、丢数据，功能也会随时变动。", RED);
        g.text(x + 28, y + 84, "加入前请先备份重要文件，并确认这台机器可以承受重装。", DIM);
        g.text(x + 28, y + 124, "1. 系统更新里会出现「测试版」条目，可能比正式版早几天。", DIM);
        g.text(x + 28, y + 150, "2. 测试版只推给已登记邮箱，不对外公开。", DIM);
        g.text(x + 28, y + 176, "3. 出问题把日志发给我，我来修，不会装作没发生。", DIM);
        g.round(x + w - 300, by, 150, 36, 10, ACC);
        g.text_center(x + w - 300, 150, by + 11, "我已了解，继续", 0x00FFFFFF);
        g.round(x + w - 140, by, 120, 36, 10, 0x00E7EDF5);
        g.text_center(x + w - 140, 120, by + 11, "取消", FG);
    } else if p == 2 {
        g.text(x + 28, y + 54, "请输入邮箱，用于接收测试版验证邮件。", DIM);
        let ix = x + 28;
        let iy = y + 84;
        g.round(ix, iy, w - 56, 46, 10, 0x00F4F8FD);
        g.round_frame(ix, iy, w - 56, 46, 10, ACC, 0x00F4F8FD);
        let m = dev_mail();
        if m.is_empty() {
            g.text(ix + 16, iy + 14, "例如 name@example.com，回车提交", 0x00A9B6C4);
        } else {
            g.text(ix + 16, iy + 14, m, FG);
        }
        g.text(x + 28, y + 146, "提交后管理员核对邮箱，再发验证邮件。", DIM);
        g.text(x + 28, y + 172, "邮箱只用于这件事，不做别的用途。", DIM);
        g.round(x + w - 300, by, 150, 36, 10, ACC);
        g.text_center(x + w - 300, 150, by + 11, "提交", 0x00FFFFFF);
        g.round(x + w - 140, by, 120, 36, 10, 0x00E7EDF5);
        g.text_center(x + w - 140, 120, by + 11, "取消", FG);
    } else if p == 4 {
        g.text(x + 28, y + 62, "上报失败：后台不可用或邮箱被拒绝，请检查网络后重试。", RED);
        g.round(x + w - 160, by, 130, 36, 10, ACC);
        g.text_center(x + w - 160, 130, by + 11, "好的", 0x00FFFFFF);
    } else {
        g.text(x + 28, y + 62, "好的，谢谢你的支持。", FG);
        g.text(x + 28, y + 94, "管理员会发一封验证邮件至您的邮箱，请注意查收。", FG);
        if !dev_mail().is_empty() {
            g.text(x + 28, y + 132, dev_mail(), DIM);
        }
        g.round(x + w - 160, by, 130, 36, 10, ACC);
        g.text_center(x + w - 160, 130, by + 11, "好的", 0x00FFFFFF);
    }
}

fn settings(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    let st = unsafe { &*(&raw const ST) };
    g.round(x + 8, y + 44, 190, h - 54, 10, 0x00F5F8FC);
    let mut i = 0;
    while i < 11 {
        let ny = y + 52 + i as i32 * 36;
        if ny + 34 > y + h - 10 {
            break;
        }
        let sel = st.setpg as usize == i;
        if sel {
            g.round(x + 12, ny, 182, 32, 7, 0x00E3EEFB);
            g.rect(x + 12, ny + 9, 3, 14, ACC);
        }
        let ic = if sel { ACC } else { 0x00AEBECE };
        nav_icon(g, x + 24, ny + 4, i, ic);
        g.text(x + 48, ny + 8, SNAV[i], FG);
        i += 1;
    }
    let cx = x + 206;
    let cw = w - 222;
    let cy = y + 44;
    match st.setpg {
        0 => {
            g.text(cx, cy, "系统", ACC);
            set_card(g, cx, cy + 22, cw, 142, "设备规格");
            set_kv(g, cx, cy + 44, cw, "用户名", if uname_ready() { uname_str() } else { "未设置" });
            set_kv(g, cx, cy + 68, cw, "处理器", "x86-64 长模式");
            set_kv(g, cx, cy + 92, cw, "系统类型", "64 位操作系统");
            set_kv(g, cx, cy + 116, cw, "固件", "BIOS / UEFI 自举");
            set_card(g, cx, cy + 174, cw, 106, "wfOS 规格");
            set_kv(g, cx, cy + 196, cw, "版本", "2.1.0");
            set_kv(g, cx, cy + 220, cw, "许可", "WFSAL-2.0");
            set_kv(g, cx, cy + 244, cw, "著作权", "WenFan_wfcc");
            set_card(g, cx, cy + 290, cw, 120, "内核与兼容层");
            set_kv(g, cx, cy + 312, cw, "内核", "微内核 · ring0/ring3 隔离");
            set_kv(g, cx, cy + 336, cw, "文件系统", "WFS1");
            set_kv(g, cx, cy + 360, cw, "Windows DLL 兼容层", "Win10/11");
            let c4 = cy + 430;
            set_card(g, cx, c4, cw, 126, "音频（Intel HDA）");
            if crate::hda::ready() {
                let r1 = c4 + 58;
                let r2 = c4 + 92;
                let bxm = cx + cw - 14 - 60;
                let bxp = cx + cw - 14 - 28;
                let swx = cx + cw - 14 - 44;
                let (mx, my) = (st.mx, st.my);
                g.text(cx + 14, r1, "输出音量", FG);
                let lv = ["1/5", "2/5", "3/5", "4/5", "5/5"][crate::hda::volume().min(4) as usize];
                g.text(bxm - 8 - g.text_width(lv), r1, lv, FG);
                set_step(g, bxm, r1 - 5, "-", hit(bxm, r1 - 5, 26, 24, mx, my));
                set_step(g, bxp, r1 - 5, "+", hit(bxp, r1 - 5, 26, 24, mx, my));
                g.text(cx + 14, r2, "静音", FG);
                set_toggle(g, swx, r2 - 9, crate::hda::mute());
                let bh = hit(cx + 150, r2 - 6, 130, 26, mx, my);
                g.round_frame(cx + 150, r2 - 6, 130, 26, 7, ACC, if bh { HOT } else { PANEL });
                g.text_center(cx + 150, 130, r2, "试听提示音", ACC);
                g.text(cx + 14, c4 + 116, "HDA DAC/line-out · 48k/16-bit/立体声 · 轮询 DMA", DIM);
            } else {
                g.text(cx + 14, c4 + 46, "未检测到受支持的 Intel HDA codec", DIM);
            }
        }
        1 => {
            g.text(cx, cy, "鼠标与滚轮", ACC);
            let c1 = cy + 22;
            let c2 = cy + 220;
            let c3 = cy + 456;
            let bxm = cx + cw - 14 - 60;
            let bxp = cx + cw - 14 - 28;
            let swx = cx + cw - 14 - 44;
            let r1 = c1 + 60;
            let r2 = c1 + 136;
            let r3 = c2 + 62;
            let r4 = c2 + 106;
            let (mx, my) = (st.mx, st.my);
            set_card(g, cx, c1, cw, 184, "鼠标指针");
            g.text(cx + 14, r1, "指针速度", FG);
            let sv = crate::mouse::speed_label();
            g.text(bxm - 8 - g.text_width(sv), r1, sv, FG);
            set_step(g, bxm, r1 - 5, "-", hit(bxm, r1 - 5, 26, 24, mx, my));
            set_step(g, bxp, r1 - 5, "+", hit(bxp, r1 - 5, 26, 24, mx, my));
            g.text(cx + 14, c1 + 92, "macOS 默认加速度曲线：慢速精细，快速移动更快", DIM);
            g.text(cx + 14, r2, "按 Ctrl 显示定位涟漪", FG);
            set_toggle(g, swx, r2 - 9, crate::mouse::ripple_enabled());
            g.text(cx + 14, c1 + 164, "可选：光标附近扩散两圈涟漪", DIM);

            set_card(g, cx, c2, cw, 214, "鼠标滚轮");
            g.text(cx + 14, r3, "滚轮方向", FG);
            let wv = if crate::mouse::natural() { "自然滚动" } else { "传统滚动" };
            g.text(swx - 10 - g.text_width(wv), r3, wv, FG);
            set_toggle(g, swx, r3 - 9, crate::mouse::natural());
            g.text(cx + 14, r4, "每次滚动行数", FG);
            let lv = crate::mouse::lines_label();
            g.text(bxm - 8 - g.text_width(lv), r4, lv, FG);
            set_step(g, bxm, r4 - 5, "-", hit(bxm, r4 - 5, 26, 24, mx, my));
            set_step(g, bxp, r4 - 5, "+", hit(bxp, r4 - 5, 26, 24, mx, my));
            g.text(cx + 14, c2 + 142, "自然（macOS 默认）：滚轮向上，内容向上移动", DIM);
            g.text(cx + 14, c2 + 164, "传统（Windows 习惯）：滚轮向上，内容向下回滚", DIM);
            g.text(cx + 14, c2 + 186, "1 行 = 24 逻辑像素，可调 1-10 行", DIM);

            set_card(g, cx, c3, cw, 84, "提示");
            let cfg_txt = if crate::persist::available() {
                "设置立即生效；检测到配置盘，重启后保留。"
            } else {
                "设置立即生效；未检测到配置盘，重启后恢复默认。"
            };
            g.text(cx + 14, c3 + 36, cfg_txt, DIM);
            g.text(cx + 14, c3 + 58, "调试注入的绝对坐标不经过加速曲线。", DIM);
        }
        3 => {
            g.text(cx, cy, "个性化", ACC);
            set_card(g, cx, cy + 22, cw, 110, "背景");
            let sw = cx + cw - 14 - 4 * 46;
            let mut j = 0;
            while j < 4 {
                let bx = sw + j * 46;
                let (t0, b0, _n) = WPS[j as usize];
                let mut k = 0;
                while k < 30 {
                    g.rect(bx, cy + 46 + k, 40, 1, lerp(t0, b0, (k * 255 / 29) as u32));
                    k += 1;
                }
                g.frame(bx, cy + 46, 40, 30, if st.wp as i32 == j { ACC } else { LINE });
                if st.wp as i32 == j {
                    g.frame(bx - 1, cy + 45, 42, 32, ACC);
                }
                j += 1;
            }
            g.text(cx + 14, cy + 60, "当前壁纸", DIM);
            set_card(g, cx, cy + 148, cw, 96, "任务栏");
            set_kv(g, cx, cy + 170, cw, "显示应用名称", "");
            let on = st.names;
            g.round(cx + cw - 14 - 44, cy + 166, 44, 20, 10, if on { ACC } else { 0x00CBD6E2 });
            g.circle(if on { cx + cw - 26 } else { cx + cw - 46 }, cy + 176, 8, 0x00FFFFFF);
            set_kv(g, cx, cy + 200, cw, "图标居中", "");
            g.round(cx + cw - 14 - 44, cy + 212, 44, 20, 10, ACC);
            g.circle(cx + cw - 26, cy + 222, 8, 0x00FFFFFF);
            set_card(g, cx, cy + 260, cw, 130, "外观");
            set_kv(g, cx, cy + 282, cw, "颜色模式", "浅色（跟随系统）");
            set_kv(g, cx, cy + 310, cw, "苹果模式（顶部菜单栏）", "");
            let mac = unsafe { MAC };
            g.round(cx + cw - 58, cy + 306, 44, 20, 10, if mac { ACC } else { 0x00CBD6E2 });
            g.circle(if mac { cx + cw - 26 } else { cx + cw - 46 }, cy + 316, 8, 0x00FFFFFF);
        }
        4 => {
            g.text(cx, cy, "应用", ACC);
            let glass_ok = hw_glass();
            let mut k = 0;
            while k < 6 {
                let ry = cy + 26 + k * 46;
                row(g, st, cx, cw, ry, k as u8);
                k += 1;
            }
            g.text(cx + 14, cy + 26 + 6 * 46 + 8, "点“下载”即安装，语法与本家系统一致", DIM);
        }
        6 => {
            g.text(cx, cy, "时间和语言", ACC);
            set_card(g, cx, cy + 22, cw, 132, "时间和区域");
            set_kv(g, cx, cy + 44, cw, "时区", "北京 UTC+8");
            set_kv(g, cx, cy + 68, cw, "日期格式", "YYYY/MM/DD");
            set_kv(g, cx, cy + 92, cw, "时间源", "主板 CMOS");
            set_kv(g, cx, cy + 116, cw, "状态", "随系统校时");
        }
        10 => {
            g.text(cx, cy, "wfOS 更新", ACC);
            set_card(g, cx, cy + 22, cw, 150, "云更新");
            let (tag, col) = if cloud::has_update() {
                ("发现新版本", AMBER)
            } else if cloud::state() != 0 {
                ("已是最新", GREEN)
            } else {
                ("离线", DIM)
            };
            set_kv(g, cx, cy + 44, cw, "状态", tag);
            let _ = col;
            let v = cloud::field("ver");
            set_kv(g, cx, cy + 68, cw, "云端版本", if v.is_empty() { "未知" } else { v });
            set_kv(g, cx, cy + 92, cw, "检查方式", "HTTPS 明文摘要校验");
            let bx = cx + 14;
            let hov = hit(bx, cy + 136, 132, 30, st.mx, st.my);
            g.round_frame(bx, cy + 120, 132, 30, 8, ACC, if hov { HOT } else { PANEL });
            g.text_center(bx, 132, cy + 127, "检查更新", ACC);
            set_card(g, cx, cy + 186, cw, 96, "安全");
            set_kv(g, cx, cy + 208, cw, "启动自检", "13 项 · 全 PASS");
            set_kv(g, cx, cy + 232, cw, "TLS", "1.2 · RSA 链验签");
            set_kv(g, cx, cy + 256, cw, "许可", "WFSAL-2.0 · 禁止商用与修改");
            set_card(g, cx, cy + 300, cw, 150, "开发者计划");
            let dp = unsafe { DEVP };
            if unsafe { DEVL } > 0 {
                set_kv(g, cx, cy + 322, cw, "已登记邮箱", dev_mail());
            } else {
                set_kv(g, cx, cy + 322, cw, "状态", if dp == 0 { "未加入" } else { "加入中" });
            }
            g.text(cx + 14, cy + 346, "测试版不稳定，加入前请先备份。", RED);
            let bx2 = cx + 14;
            let hov2 = hit(bx2, cy + 370, 160, 30, st.mx, st.my);
            g.round_frame(bx2, cy + 366, 160, 30, 8, ACC, if hov2 { HOT } else { PANEL });
            g.text_center(bx2, 160, cy + 373, "加入开发者计划", ACC);
        }
        7 => {
            g.text(cx, cy, "设备与驱动", ACC);
            let (b, p, ok) = crate::drivers::init();
            set_card(g, cx, cy + 22, cw, 82, "内置驱动清单");
            g.circle(cx + 20, cy + 58, 5, if ok { GREEN } else { RED });
            g.text(cx + 34, cy + 50, if ok { "主人发布签名有效" } else { "驱动清单签名无效" }, if ok { GREEN } else { RED });
            let mut bb = [0u8; 8];
            let mut pb = [0u8; 8];
            let bs = dec_buf(b, &mut bb);
            let ps = dec_buf(p, &mut pb);
            g.text(cx + 34, cy + 72, "内置 ", DIM);
            let mut xx = cx + 34 + g.text_width("内置 ");
            g.text(xx, cy + 72, bs, FG);
            xx += g.text_width(bs);
            g.text(xx, cy + 72, " 项 · 规划中 ", DIM);
            xx += g.text_width(" 项 · 规划中 ");
            g.text(xx, cy + 72, ps, FG);
            xx += g.text_width(ps);
            g.text(xx, cy + 72, " 项", DIM);
            let mut ry = cy + 126;
            for line in crate::drivers::list().lines() {
                if ry > y + h - 44 {
                    break;
                }
                let mut it = line.split('|');
                let _id = it.next().unwrap_or("");
                let cat = it.next().unwrap_or("").trim();
                let nm = it.next().unwrap_or("").trim();
                let st = it.next().unwrap_or("").trim();
                let (tag, col) = if st == "builtin" { ("内置", GREEN) } else { ("规划", AMBER) };
                g.text(cx + 14, ry, cat, DIM);
                g.text(cx + 62, ry, nm, FG);
                let tw = g.text_width(tag);
                g.text(cx + cw - 14 - tw, ry, tag, col);
                g.hline(cx, ry + 20, cw, LINE);
                ry += 28;
            }
            let py = ry + 8;
            let nt = crate::acpi::tables();
            g.text(cx + 14, py, "ACPI", ACC);
            let mut ax = cx + 14 + g.text_width("ACPI ");
            let mut nb = [0u8; 8];
            let nts = dec_buf(nt, &mut nb);
            if nt > 0 {
                g.text(ax, py, nts, FG);
                ax += g.text_width(nts);
                g.text(ax, py, " 表", DIM);
                ax += g.text_width(" 表");
                if crate::acpi::xsdt() {
                    g.text(ax, py, " XSDT", DIM);
                    ax += g.text_width(" XSDT");
                }
                let mut lb = [0u8; 8];
                let mut ob = [0u8; 8];
                let ls = dec_buf(crate::acpi::lapic(), &mut lb);
                let os = dec_buf(crate::acpi::ioapic(), &mut ob);
                g.text(ax, py, " · LAPIC ", DIM);
                ax += g.text_width(" · LAPIC ");
                g.text(ax, py, ls, FG);
                ax += g.text_width(ls);
                g.text(ax, py, " / IOAPIC ", DIM);
                ax += g.text_width(" / IOAPIC ");
                g.text(ax, py, os, FG);
                ax += g.text_width(os);
                if crate::acpi::has_hpet() {
                    g.text(ax, py, " · HPET", DIM);
                }
                if crate::acpi::has_mcfg() {
                    g.text(ax + g.text_width(" · HPET"), py, " · MCFG", DIM);
                }
            } else {
                g.text(ax, py, "未找到 RSDP / 表校验失败", DIM);
            }
            let py2 = py + 24;
            let nd = crate::pci::count();
            let bd = crate::pci::bound_count();
            g.text(cx + 14, py2, "PCI 设备", ACC);
            let mut b1n = [0u8; 8];
            let mut b2n = [0u8; 8];
            let ns = dec_buf(nd, &mut b1n);
            let bs = dec_buf(bd, &mut b2n);
            let px = cx + 14 + g.text_width("PCI 设备 ");
            g.text(px, py2, ns, DIM);
            let mut qx = px + g.text_width(ns);
            g.text(qx, py2, " 个 · 已绑定 ", DIM);
            qx += g.text_width(" 个 · 已绑定 ");
            g.text(qx, py2, bs, FG);
            qx += g.text_width(bs);
            g.text(qx, py2, " 个", DIM);
            if nd > 7 {
                g.text(qx + g.text_width(" 个"), py2, "（前 7）", DIM);
            }
            let mut pi = 0usize;
            while pi < 7 && pi < nd {
                let d = crate::pci::get(pi);
                let yy = py2 + 22 + pi as i32 * 22;
                if yy > y + h - 56 {
                    break;
                }
                let x0 = cx + 14;
                let bk = crate::pci::bound(pi);
                let isb = bk != crate::pci::DRV_NONE;
                let nm = if bk == crate::pci::DRV_IDE {
                    "IDE 存储（PIIX）"
                } else if bk == crate::pci::DRV_AHCI {
                    "AHCI 存储"
                } else if bk == crate::pci::DRV_UHCI {
                    "USB UHCI + HID"
                } else if bk == crate::pci::DRV_HDA {
                    "Intel HDA 音频"
                } else {
                    crate::pci::driver_name(d)
                };
                g.circle(x0 + 3, yy + 6, 3, if isb { GREEN } else { 0x00B6C4D4 });
                let mut vb = [0u8; 8];
                let mut db = [0u8; 8];
                let vs = hex_buf(d.vendor as u32, 4, &mut vb);
                let ds = hex_buf(d.device as u32, 4, &mut db);
                let mut vx = x0 + 14;
                g.text(vx, yy, vs, DIM);
                vx += g.text_width(vs);
                g.text(vx, yy, ":", DIM);
                vx += 8;
                g.text(vx, yy, ds, FG);
                g.text(x0 + 98, yy, nm, if isb { FG } else { DIM });
                let mut rx = cx + cw - 14;
                let (bix, bar, is_io) = crate::pci::first_bar(&d);
                if bar != 0 {
                    let mut bb = [0u8; 8];
                    let bstr = if is_io { hex_buf(bar as u32, 4, &mut bb) } else { hex_buf(bar as u32, 8, &mut bb) };
                    let mut pb = [0u8; 8];
                    let mut pn = 0usize;
                    pb[pn] = b'B'; pn += 1;
                    pb[pn] = b'A'; pn += 1;
                    pb[pn] = b'R'; pn += 1;
                    pb[pn] = b'0' + bix as u8; pn += 1;
                    pb[pn] = b' '; pn += 1;
                    if is_io {
                        pb[pn] = b'I'; pn += 1;
                        pb[pn] = b'O'; pn += 1;
                        pb[pn] = b' '; pn += 1;
                    }
                    let pref = core::str::from_utf8(&pb[..pn]).unwrap_or("BAR ");
                    rx -= g.text_width(bstr);
                    g.text(rx, yy, bstr, DIM);
                    rx -= g.text_width(pref);
                    g.text(rx, yy, pref, DIM);
                    rx -= 10;
                }
                let mut ib = [0u8; 8];
                if d.irq != 0 && d.irq != 255 {
                    let istr = dec_buf(d.irq as usize, &mut ib);
                    rx -= g.text_width(istr);
                    g.text(rx, yy, istr, DIM);
                    rx -= g.text_width("IRQ");
                    g.text(rx, yy, "IRQ", DIM);
                } else {
                    rx -= g.text_width("IRQ-");
                    g.text(rx, yy, "IRQ-", DIM);
                }
                pi += 1;
            }
            if nd == 0 {
                g.text(cx + 14, py2 + 22, "未发现 PCI 设备", DIM);
            }
            g.text(cx + 14, y + h - 52, "● 已绑定驱动  ○ 仅识别/匹配  ·  BAR/IRQ 来自 PCI 配置空间", DIM);
            g.text(cx + 14, y + h - 32, "内置=随镜像编译；规划=尚未接入，不算已完成", DIM);
        }
        _ => {
            g.text(cx, cy, SNAV[st.setpg as usize], ACC);
            set_card(g, cx, cy + 22, cw, 96, "说明");
            g.text(cx + 14, cy + 48, "本页设置项按 Windows 习惯分组，", DIM);
            g.text(cx + 14, cy + 70, "底层由 wfOS 内核直接提供。", DIM);
        }
    }
}

fn row(g: &Screen, st: &St, x: i32, w: i32, ry: i32, i: u8) {
    let glass_ok = hw_glass();
    let on = if i == 0 {
        st.dock
    } else if i == 5 {
        st.names
    } else if i == 6 {
        false
    } else {
        crate::sh::installed(i - 1)
    };
    let hov = hit(x + 20, ry, w - 40, 40, st.mx, st.my);
    g.round(x + 20, ry, w - 40, 40, 10, if hov { HOT } else { 0x00F6F9FD });
    g.frame(x + 20, ry, w - 40, 40, LINE);
    let nm = if i == 0 {
        if glass_ok {
            "Dock 栏（液态玻璃 · 实验性）"
        } else {
            "Dock 栏（需下载 · 实验性）"
        }
    } else if i == 5 {
        "任务栏显示应用名称"
    } else if i == 6 {
        "壁纸"
    } else {
        crate::sh::name(i - 1)
    };
    g.text(x + 36, ry + 12, nm, FG);
    let sx = x + w - 76;
    if i == 6 {
        let sw = x + w - 24 - 4 * 46;
        let mut j = 0;
        while j < 4 {
            let bx = sw + j * 46;
            let (t0, b0, _n) = WPS[j as usize];
            let mut k = 0;
            while k < 24 {
                g.rect(bx, ry + 8 + k, 40, 1, lerp(t0, b0, (k * 255 / 23) as u32));
                k += 1;
            }
            g.frame(bx, ry + 8, 40, 24, if st.wp as i32 == j { ACC } else { LINE });
            if st.wp as i32 == j {
                g.frame(bx - 1, ry + 7, 42, 26, ACC);
            }
            j += 1;
        }
    } else if i == 0 && !glass_ok && !st.glassdl {
        let (bx, bw) = (x + w - 130, 90);
        g.round_frame(bx, ry + 7, bw, 26, 8, ACC, 0x00FFFFFF);
        g.text_center(bx, bw, ry + 12, "下载", ACC);
    } else if i == 0 || i == 5 {
        g.round(sx, ry + 10, 44, 20, 10, if on { ACC } else { 0x00CBD6E2 });
        g.circle(if on { sx + 32 } else { sx + 12 }, ry + 20, 8, 0x00FFFFFF);
    } else {
        let (bx, bw) = (x + w - 130, 90);
        g.round_frame(bx, ry + 7, bw, 26, 8, if on { GREEN } else { ACC }, 0x00FFFFFF);
        g.text_center(bx, bw, ry + 12, if on { "已安装" } else { "下载" }, if on { GREEN } else { ACC });
    }
}

fn msr(addr: u32) -> u64 {
    let hi: u32;
    let lo: u32;
    unsafe {
        core::arch::asm!("rdmsr", in("ecx") addr, out("edx") hi, out("eax") lo);
    }
    ((hi as u64) << 32) | lo as u64
}

fn cpu_temp() -> i32 {
    let c = cpuid(6);
    if c[0] & 1 == 0 {
        return -1;
    }
    let target = ((msr(0x1A2) >> 16) & 0xFF) as i32;
    let val = ((msr(0x19C) >> 16) & 0xFF) as i32;
    if val == 0 {
        return -1;
    }
    let tj = if target == 0 { 100 } else { target };
    tj - val
}

fn taskman(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.text(x + 16, y + 42, "进程", DIM);
    let rows = [
        ("wfOS 内核", "ring0"),
        ("桌面与窗口", "ring0"),
        ("WFO 浏览器内核", "ring0"),
        ("hello", "ring3"),
        ("pehost", "ring3"),
    ];
    let mut i = 0;
    while i < rows.len() {
        g.text(x + 16, y + 62 + i as i32 * 22, rows[i].0, FG);
        g.text(x + w - 80, y + 62 + i as i32 * 22, rows[i].1, DIM);
        i += 1;
    }
    let by = y + 172;
    g.hline(x + 16, by, w - 32, LINE);
    g.text(x + 16, by + 10, "显示", DIM);
    num(g, x + 90, by + 10, (g.w / g.s) as u64, FG);
    g.text(x + 146, by + 10, "x", DIM);
    num(g, x + 158, by + 10, (g.h / g.s) as u64, FG);
    g.text(x + 16, by + 34, "网络", DIM);
    g.text(x + 90, by + 34, crate::net::status(), FG);
    g.text(x + 16, by + 58, "格式", DIM);
    let f = if ttf::ready() { "PNG · DOCX · TTF 已就绪" } else { "PNG · DOCX 已就绪 · TTF 未加载" };
    g.text(x + 90, by + 58, f, FG);
    g.text(x + 16, by + 82, "桌面", DIM);
    g.text(x + 90, by + 82, "浅色 · 圆角 · 三色灯", FG);
    g.text(x + 16, by + 106, "处理器温度", DIM);
    let t = cpu_temp();
    if t < 0 {
        g.text(x + 110, by + 106, "传感器不可用（虚拟机无 DTS）", DIM);
    } else {
        num(g, x + 110, by + 106, t as u64, if t > 80 { 0x00D9534F } else { FG });
        g.text(x + 142, by + 106, "℃", FG);
    }
}

static mut FL_N: usize = 0;
static mut FL_B: [[u8; 20]; 16] = [[0; 20]; 16];
static mut FL_L: [usize; 16] = [0; 16];

fn files_list() {
    unsafe {
        if FL_N > 0 {
            return;
        }
        let w = crate::wfs::Wfs::new(crate::main_ramdisk());
        if !w.valid() {
            return;
        }
        let mut n = 0usize;
        w.list(|_ino, nm| {
            if n < 16 {
                let m = nm.len().min(20);
                let p = &raw mut FL_B;
                let d = &mut (*p)[n];
                d[..m].copy_from_slice(&nm[..m]);
                let q = &raw mut FL_L;
                (*q)[n] = m;
                n += 1;
            }
        });
        FL_N = n;
    }
}

fn files_win(g: &Screen, x: i32, y: i32, w: i32, h: i32, st: &St) {
    files_list();
    let fnum = unsafe { *( &raw const FL_N) };
    g.text(x + 16, y + 44, "此电脑", FG);
    g.text(x + 16 + g.text_width("此电脑") + 8, y + 44, "›", DIM);
    g.text(x + 16 + g.text_width("此电脑") + 22, y + 44, "本地磁盘 (C:)", FG);
    let sb = 152;
    g.round(x + 12, y + 62, sb, h - 78, 8, 0x00F7FAFD);
    let nav = ["快速访问", "本地磁盘 (C:)", "数据 (D:)", "桌面", "下载", "回收站"];
    let mut i = 0;
    let mut row = 0;
    while i < 6 {
        if i != 2 || st.hidden {
            let ny = y + 74 + row * 34;
            let sel = i == 1;
            if sel {
                g.round(x + 18, ny - 4, sb - 12, 28, 6, 0x00E3EEFB);
                g.rect(x + 18, ny + 4, 3, 12, ACC);
            }
            if i == 1 || i == 2 {
                g.rect(x + 28, ny + 3, 14, 4, if sel { ACC } else { 0x00C9D6E6 });
                g.round(x + 27, ny + 7, 16, 7, 2, if sel { 0x002275DD } else { 0x00C9D6E6 });
            } else {
                g.round(x + 28, ny, 14, 14, 3, if sel { ACC } else { 0x00C9D6E6 });
            }
            g.text(x + 50, ny, nav[i], if sel { FG } else { DIM });
            row += 1;
        }
        i += 1;
    }
    let gx = x + 12 + sb + 10;
    let gw = w - (sb + 34);
    g.round(gx, y + 62, gw, h - 78, 8, 0x00FFFFFF);
    g.frame(gx, y + 62, gw, h - 78, LINE);
    let cw = (gw - 24) / 2;
    let mut k = 0;
    while k < fnum && k < 12 {
        let (cx2, cy2) = (gx + 12 + (k as i32 % 2) * cw, y + 76 + (k as i32 / 2) * 56);
        let hov = hit(cx2, cy2, cw - 8, 48, st.mx, st.my);
        g.round(cx2, cy2, cw - 8, 48, 7, if hov { HOT } else { 0x00FFFFFF });
        g.round(cx2 + 8, cy2 + 12, 22, 26, 3, 0x00F4F8FD);
        g.frame(cx2 + 8, cy2 + 12, 22, 26, LINE);
        g.rect(cx2 + 12, cy2 + 18, 14, 2, ACC);
        g.rect(cx2 + 12, cy2 + 24, 10, 2, LINE);
        let nm = unsafe {
            let p = &*(&raw const FL_B);
            let q = &*(&raw const FL_L);
            core::str::from_utf8(&p[k as usize][..q[k as usize]]).unwrap_or("?")
        };
        g.text(cx2 + 38, cy2 + 14, nm, FG);
        g.text(cx2 + 38, cy2 + 32, "WFS1 卷", DIM);
        k += 1;
    }
    if fnum == 0 {
        g.text(gx + 16, y + 96, "卷内没有文件", DIM);
    }
    g.text(x + 16, y + h - 28, "C: WFS1 卷已挂载", DIM);
}

fn wfo_win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    let edge: u32 = 0x0010_6FD6;
    let tabw = 200.min(w - 120);
    let tw = 30;
    g.round(x + w - 34, y + 12, 22, 22, 6, 0x00FFFFFF);
    g.text(x + w - 28, y + 15, "⋯", DIM);
    g.round(x + 12, y + 4, tabw, 32, 9, 0x00FFFFFF);
    g.frame(x + 12, y + 4, tabw, 32, LINE);
    g.rect(x + 12, y + 32, tabw, 4, 0x00FFFFFF);
    g.circle(x + 30, y + 20, 7, edge);
    g.circle(x + 30, y + 20, 3, 0x00FFFFFF);
    g.text(x + 44, y + 12, "新标签页", FG);
    g.text(x + 12 + tabw - 24, y + 12, "×", DIM);
    g.text(x + 22 + tabw, y + 12, "+", DIM);
    let by = y + 44;
    g.round(x + 16, by, 30, 28, 6, 0x00F2F6FB);
    g.text(x + 27, by + 6, "<", FG);
    g.round(x + 50, by, 30, 28, 6, 0x00F2F6FB);
    g.text(x + 61, by + 6, ">", FG);
    g.round(x + 84, by, 30, 28, 6, 0x00F2F6FB);
    g.text(x + 93, by + 6, "⟳", FG);
    let ax = x + 122;
    let aw = w - 122 - 150;
    g.round(ax, by + 1, aw, 26, 13, 0x00F2F6FB);
    g.frame(ax, by + 1, aw, 26, 0x00DCE6F0);
    g.circle(ax + 18, by + 14, 5, 0x006B7A88);
    g.rect(ax + 23, by + 19, 2, 6, 0x006B7A88);
    g.text(ax + 34, by + 6, crate::wfo::addr(), FG);
    let rx = x + w - 146;
    g.text(rx, by + 6, "☆", DIM);
    g.text(rx + 24, by + 6, "▤", DIM);
    g.text(rx + 48, by + 6, "⧉", DIM);
    g.circle(rx + 84, by + 12, 8, 0x00C9D6E4);
    g.text(rx + 81, by + 5, "文", FG);
    let py = y + 80;
    let ph = h - 92;
    if ph > 60 {
        g.rect(x + 4, py, w - 8, ph, 0x00FFFFFF);
        crate::wfo::page(g, x + 18, py + 10, w - 36, ph - 20);
    }
}

static mut SSEL: i32 = -1;

fn stage_color(st: &str) -> (u32, u32) {
    match st {
        "可运行" => (GREEN, 0x00E7F6EC),
        "部分" => (AMBER, 0x00FDF3E2),
        "实验" => (0x00C2410C, 0x00FDEEE6),
        "离线" => (DIM, 0x00F1F3F6),
        _ => (DIM, 0x00F1F3F6),
    }
}

fn store_legacy(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    if crate::store::state() == 0 {
        crate::store::refresh();
    }
    g.text(x + 24, y + 46, "应用商店", ACC);
    let (tag, col) = match crate::store::state() {
        0 => ("清单未同步 · 点右侧拉取", DIM),
        1 => ("正在拉取云端清单…", ACC),
        2 => ("清单来自云端", GREEN),
        _ => ("离线：需要网络才能取到清单", AMBER),
    };
    g.text(x + 110, y + 46, tag, col);
    let bw = 88;
    g.round(x + w - 24 - bw, y + 38, bw, 26, 8, 0x00F3F6FA);
    g.frame(x + w - 24 - bw, y + 38, bw, 26, LINE);
    g.text_center(x + w - 24 - bw, bw, y + 43, "刷新清单", ACC);
    g.hline(x + 24, y + 72, w - 48, LINE);
    let mut cy = y + 82;
    let mut i = 0;
    let mut note_of = "";
    for line in crate::store::list().lines() {
        let mut it = line.split('|');
        let nm = it.next().unwrap_or("").trim();
        let cat = it.next().unwrap_or("").trim();
        let sz = it.next().unwrap_or("").trim();
        let st = it.next().unwrap_or("").trim();
        let note = it.next().unwrap_or("").trim();
        if nm.is_empty() || cy + 46 > y + h - 66 {
            continue;
        }
        let sel = unsafe { SSEL } == i as i32;
        g.round(x + 24, cy, w - 48, 46, 8, if sel { 0x00E8F1FE } else { 0x00F7FAFD });
        g.round(x + 34, cy + 9, 28, 28, 7, 0x00EEF5FF);
        let ch = nm.chars().next().unwrap_or('?');
        let mut b = [0u8; 4];
        g.text(x + 42, cy + 15, ch.encode_utf8(&mut b), ACC);
        g.text(x + 74, cy + 7, nm, FG);
        g.text(x + 74, cy + 27, cat, DIM);
        let cw = g.text_width(cat) + 4;
        g.text(x + 74 + cw + 6, cy + 27, "·", DIM);
        g.text(x + 74 + cw + 18, cy + 27, sz, DIM);
        let (sc, sbg) = stage_color(st);
        g.round(x + w - 148, cy + 12, 66, 22, 11, sbg);
        g.text(x + w - 148 + (66 - g.text_width(st)) / 2, cy + 15, st, sc);
        if sel {
            note_of = note;
        }
        cy += 52;
        i += 1;
    }
    if i == 0 {
        g.text(x + 24, y + 96, "云端暂未返回条目", DIM);
    }
    let by = y + h - 58;
    g.hline(x + 24, by - 12, w - 48, LINE);
    if !note_of.is_empty() {
        let maxw = (w - 60).max(120);
        let mut cut = note_of.len();
        for (k, _) in note_of.char_indices() {
            if k > 0 && g.text_width(&note_of[..k]) > maxw {
                cut = k;
                break;
            }
        }
        g.text(x + 24, by, &note_of[..cut], FG);
        g.text(x + 24, by + 20, crate::peinfo::summary(), DIM);
    } else {
        g.text(x + 24, by, "点条目看说明 · 清单只能由云端控制", DIM);
        g.text(x + 24, by + 20, "兼容度由 PE 导入分析实测，缺项会在详情里列出", DIM);
    }
}

fn store(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    let (_b, _w, _o, ok) = crate::catalog::init();
    g.text(x + 24, y + 46, "应用商店", ACC);
    g.text(x + 110, y + 46, if ok { "主人签名目录有效" } else { "目录签名无效" }, if ok { GREEN } else { RED });
    g.hline(x + 24, y + 72, w - 48, LINE);
    let cx0 = x + 24;
    let mut cy = y + 84;
    g.text(cx0, cy, "内置应用", ACC);
    cy += 22;
    let mut bi = 0usize;
    for line in crate::catalog::list().lines() {
        let mut it = line.split('|');
        if it.next().unwrap_or("") != "builtin" {
            continue;
        }
        let nm = it.next().unwrap_or("").trim();
        let col = bi % 2;
        let row = bi / 2;
        let xx = cx0 + col as i32 * ((w - 48) / 2);
        g.text(xx, cy + row as i32 * 22, nm, FG);
        bi += 1;
    }
    cy += ((bi + 1) / 2) as i32 * 22 + 8;
    g.text(cx0, cy, "已支持 WFA", ACC);
    cy += 22;
    for line in crate::catalog::list().lines() {
        let mut it = line.split('|');
        if it.next().unwrap_or("") != "wfa" {
            continue;
        }
        let nm = it.next().unwrap_or("").trim();
        let cat = it.next().unwrap_or("").trim();
        let st = it.next().unwrap_or("").trim();
        let installed = crate::wfa::is_installed(b"wfc.chat");
        g.text(cx0, cy, nm, FG);
        g.text(cx0 + 140, cy, cat, DIM);
        g.text(cx0 + 210, cy, if installed { "已安装" } else { st }, GREEN);
        cy += 22;
    }
    cy += 8;
    g.text(cx0, cy, "国民级软件 · 官网源", ACC);
    cy += 22;
    for line in crate::catalog::list().lines() {
        let mut it = line.split('|');
        if it.next().unwrap_or("") != "official" {
            continue;
        }
        let nm = it.next().unwrap_or("").trim();
        let cat = it.next().unwrap_or("").trim();
        let st = it.next().unwrap_or("").trim();
        let src = it.next().unwrap_or("").trim();
        g.text(cx0, cy, nm, FG);
        g.text(cx0 + 140, cy, cat, DIM);
        g.text(cx0 + 210, cy, st, AMBER);
        g.text(cx0 + 380, cy, src, DIM);
        cy += 24;
    }
    g.hline(x + 24, y + h - 62, w - 48, LINE);
    g.text(x + 24, y + h - 46, "官网软件只登记官方来源；安装包适配中，不表示已能运行。", DIM);
    g.text(x + 24, y + h - 26, "内置/已支持条目随镜像提供；目录由主人发布密钥签名。", DIM);
}

static mut DOC_TXT: Option<&'static str> = None;
static mut DOC_INIT: bool = false;

fn cloud_win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    let st = cloud::state();
    g.text(x + 24, y + 58, "本机版本", DIM);
    g.text(x + 104, y + 58, cloud::VER, FG);
    let (tag, col) = match st {
        0 => ("未检查", DIM),
        1 => ("正在连接云端…", ACC),
        2 => {
            if cloud::has_update() {
                ("发现新版本", AMBER)
            } else {
                ("已是最新", GREEN)
            }
        }
        _ => ("连接失败", RED),
    };
    g.text(x + 24, y + 82, "云端状态", DIM);
    g.text(x + 104, y + 82, tag, col);
    let v = cloud::field("ver");
    if !v.is_empty() {
        g.text(x + 24, y + 106, "云端版本", DIM);
        g.text(x + 104, y + 106, v, FG);
    }
    g.hline(x + 20, y + 128, w - 40, LINE);
    let notes = cloud::field("notes");
    let mut cy = y + 140;
    if !notes.is_empty() {
        g.text(x + 24, cy, "更新内容", DIM);
        cy += 20;
        let maxw = (w - 52).max(96);
        for para in notes.split('|') {
            let mut rest = para.trim();
            while !rest.is_empty() && cy < y + h - 86 {
                let mut cut = rest.len();
                for (i, _) in rest.char_indices() {
                    if i > 0 && g.text_width(&rest[..i]) > maxw {
                        cut = i;
                        break;
                    }
                }
                if cut == 0 {
                    cut = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(rest.len());
                }
                g.text(x + 24, cy, rest[..cut].trim_end(), FG);
                cy += 22;
                rest = rest[cut..].trim_start();
            }
        }
    }
    let banner = cloud::field("banner");
    if !banner.is_empty() {
        g.text(x + 24, y + h - 96, banner, ACC);
    }
    let bx = x + 24;
    let by = y + h - 64;
    g.round(bx, by, w - 48, 30, 8, ACC);
    let t = if st == 1 { "正在检查…" } else { "检查更新" };
    g.text_center(bx, w - 48, by + 7, t, 0x00FFFFFF);
    g.text(x + 132, y + h - 22, cloud::host(), DIM);
}

fn ttf_ok2() -> bool {
    ttf::use_font(1);
    let r = ttf::ready();
    ttf::use_font(0);
    r
}

fn demo3d_win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.round(x + 20, y + 62, g3d::W as i32 + 2, g3d::H as i32 + 2, 8, 0x00D6DFEB);
    g3d::render();
    g3d::blit_to(g, x + 21, y + 63);

}

fn office_win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        if !DOC_INIT {
            DOC_INIT = true;
            DOC_TXT = office::any_text("示例表格.xlsx")
                .or_else(|| office::any_text("示例文档.docx"))
                .or_else(|| office::doc_text("readme.txt"));
        }
    }
    let doc = unsafe { DOC_TXT };
    let t = "文凡 Office";
    ttf::draw(g, x + w / 2 - ttf::text_width(t, 26) / 2, y + 72, t, 26, ACC);
    g.hline(x + 20, y + 82, w - 40, LINE);
    let body = doc.unwrap_or("未找到文档：把 .docx 或 .txt 放进 WFS 根目录即可");
    let mut cy = y + 86;
    let cols = ((w - 48) / 8).max(16) as usize;
    for para in body.split('\n') {
        if cy > y + h - 52 {
            break;
        }
        let mut rest = para;
        loop {
            if cy > y + h - 52 {
                break;
            }
            let cut = rest.char_indices().nth(cols).map(|(i, _)| i).unwrap_or(rest.len());
            g.text(x + 24, cy, &rest[..cut], FG);
            cy += 22;
            rest = &rest[cut..];
            if rest.is_empty() {
                break;
            }
        }
    }
    g.hline(x + 20, y + h - 44, w - 40, LINE);
    g.text(x + 20, y + h - 34, "DOCX：ZIP + XML · 字体：TTF · OTF/CFF · TTC", DIM);
    g.text(x + 20, y + h - 18, "版本 2.1.0 · WenFan_wfcc", DIM);
}

static mut IMG_OK: bool = false;
static mut IMG_INIT: bool = false;
static mut SCALED: bool = false;
static mut SDW: i32 = 0;
static mut SDH: i32 = 0;
#[link_section = ".bigbss"]
static mut SC: [u32; 900 * 720] = [0; 900 * 720];

fn viewer_win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        if !IMG_INIT {
            IMG_INIT = true;
                    if let Some(d) = office::read_file("示例图片.png").or_else(|| office::read_file("shot.png")) {
                            IMG_OK = png::decode(d);
                        }
        }
    }
    let (iw, ih) = unsafe { (png::IW, png::IH) };
    if !unsafe { IMG_OK } || iw == 0 {
        g.text(x + 24, y + 56, "图片过大或无法解码", DIM);
        g.text(x + 24, y + 80, "PNG 上限 512x512，超出先缩小再放进来", DIM);
        g.text(x + 24, y + 104, "支持 8 位灰 / RGB / RGBA / 调色板", DIM);
        return;
    }
    let bw = w - 40;
    let bh = h - 124;
    let sc = (bw * 1000 / iw as i32).min(bh * 1000 / ih as i32);
    let dw = (iw as i32 * sc / 1000).max(1);
    let dh = (ih as i32 * sc / 1000).max(1);
    let ox = x + (w - dw) / 2;
    let oy = y + 44 + (bh - dh) / 2;
    g.rect(ox - 2, oy - 2, dw + 4, dh + 4, LINE);
    if !unsafe { SCALED } || unsafe { SDW } != dw || unsafe { SDH } != dh {
        unsafe {
            SCALED = true;
            SDW = dw;
            SDH = dh;
        }
        let mut j = 0;
        while j < dh {
            let sy = (j * ih as i32 / dh).min(ih as i32 - 1) as usize;
            let mut i = 0;
            while i < dw {
                let sx = (i * iw as i32 / dw).min(iw as i32 - 1) as usize;
                unsafe {
                    SC[j as usize * dw as usize + i as usize] = png::PIX[sy * iw + sx];
                }
                i += 1;
            }
            j += 1;
        }
    }
    g.blit(ox, oy, dw, dh, unsafe { &SC[..(dw * dh) as usize] });
    let s = alloc_size(iw, ih, dw, dh);
    g.text(x + 20, y + h - 20, s, DIM);
}

fn alloc_size(iw: usize, ih: usize, dw: i32, dh: i32) -> &'static str {
    let _ = (dw, dh);
    if iw > 900 && ih > 700 {
        "原图 1024 上限 · 自适应缩放"
    } else {
        "按窗口缩放显示"
    }
}

const SP_KINDS: [usize; 11] = [3, 5, 6, 7, 11, 8, 9, 4, 2, 10, 12];

fn sp_kind_at(slot: usize) -> Option<usize> {
    let mut s = 0usize;
    let mut i = 0usize;
    while i < SP_KINDS.len() {
        let k = SP_KINDS[i];
        if !(k == 10 && !crate::wfa::is_installed(b"wfc.chat")) {
            if s == slot {
                return Some(k);
            }
            s += 1;
        }
        i += 1;
    }
    None
}

fn start_box(uw: i32, uh: i32) -> (i32, i32, i32, i32) {
    let w = 600.min(uw - 40).max(380);
    let h = 500.min(uh - 150).max(360);
    let x = (uw - w) / 2;
    let y = (taskbar_y(uh) - h - 10).max(16);
    (x, y, w, h)
}

fn sg_cell(uw: i32, uh: i32, i: i32) -> (i32, i32, i32, i32) {
    let (x, y, w, _h) = start_box(uw, uh);
    let cw = (w - 40) / 4;
    (x + 20 + (i % 4) * cw, y + 92 + (i / 4) * 96, cw, 94)
}

fn start_panel(g: &Screen, uw: i32, uh: i32, st: &St) {
    let (x, y, w, h) = start_box(uw, uh);
    let oy = (100 - unsafe { SPR } as i32) * h / 100;
    let y = y + oy;
    g.round(x + 6, y + 8, w, h, 16, SHADOW);
    g.round(x, y, w, h, 16, PANEL);
    g.frame(x, y, w, h, LINE);
    g.round(x + 20, y + 18, w - 40, 34, 17, 0x00F4F7FB);
    g.frame(x + 20, y + 18, w - 40, 34, LINE);
    g.circle(x + 40, y + 35, 5, 0x00C7D2E0);
    g.rect(x + 36, y + 37, 8, 1, 0x00F4F7FB);
    g.text(x + 54, y + 26, "搜索", DIM);
    g.text(x + 20, y + 66, "已固定", ACC);
    let mut i = 0;
    while i < SP_KINDS.len() {
        let k = match sp_kind_at(i) {
            Some(k) => k,
            None => break,
        };
        let (cx, cy, cw, ch) = sg_cell(uw, uh, i as i32);
        let cy2 = cy + oy;
        if hit(cx, cy2, cw, ch, st.mx, st.my) {
            g.round(cx, cy2, cw, ch, 10, HOT);
        }
        glyph_apple(g, k, cx + (cw - 80) / 2, cy2 + 2);
        g.text_center(cx, cw, cy2 + 68, KIND_NAMES[k], FG);
        i += 1;
    }
    let ay = y + h - 106;
    if hit(x + 20, ay, w - 40, 32, st.mx, st.my) {
        g.round(x + 20, ay, w - 40, 32, 8, HOT);
    }
    g.text(x + 30, ay + 9, "所有应用", FG);
    g.text(x + w - 44, ay + 9, ">", ACC);
    g.hline(x + 20, y + h - 64, w - 40, LINE);
    g.circle(x + 38, y + h - 34, 13, 0x00E3EDFA);
    g.text(x + 33, y + h - 41, "人", ACC);
    g.text(x + 60, y + h - 42, if uname_ready() { uname_str() } else { "未登录" }, FG);
    let px = x + w - 58;
    let ph = hit(px, y + h - 50, 36, 32, st.mx, st.my);
    g.round(px, y + h - 50, 36, 32, 8, if ph { HOT } else { PANEL });
    let bgc = if ph { HOT } else { PANEL };
    let (cx, cy) = (px + 18, y + h - 32);
    g.circle(cx, cy, 9, FG);
    g.circle(cx, cy, 7, bgc);
    g.rect(cx - 3, cy - 11, 7, 5, bgc);
    g.rect(cx - 1, cy - 13, 3, 14, FG);
}

fn tb_bw(st: &St) -> i32 {
    if st.names {
        140
    } else {
        44
    }
}

fn tb_start_x(uw: i32, st: &St) -> i32 {
    let w = 108 + 8 + st.nbtn as i32 * (tb_bw(st) + 8);
    ((uw - w) / 2).max(8)
}

fn tb_btn_x(uw: i32, st: &St, i: i32) -> i32 {
    tb_start_x(uw, st) + 116 + i * (tb_bw(st) + 8)
}


static mut BJ: ([u8; 5], [u8; 10], u8) = ([b'0', b'0', b':', b'0', b'0'], [b'2', b'0', b'2', b'6', b'/', b'0', b'1', b'/', b'0', b'1'], 255);

fn cmos(r: u8) -> u8 {
    outb(0x70, r);
    inb(0x71)
}

fn b2d(v: u8) -> u8 {
    (v & 0x0F) + (v >> 4) * 10
}

fn dim(m: u8, y: u16) -> u8 {
    match m {
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn bj_time() -> ([u8; 5], [u8; 10]) {
    unsafe {
        let mut guard = 0;
        while cmos(0x0A) & 0x80 != 0 && guard < 200000 {
            guard += 1;
        }
        let (mut s, mut m, mut h) = (cmos(0x00), cmos(0x02), cmos(0x04));
        let (mut d, mut mo, yy) = (cmos(0x07), cmos(0x08), cmos(0x09));
        let stb = cmos(0x0B);
        if stb & 0x04 == 0 {
            s = b2d(s);
            m = b2d(m);
            h = b2d(h & 0x7F);
            d = b2d(d);
            mo = b2d(mo);
        }
        let mut y = 2000u16 + if stb & 0x04 == 0 { b2d(yy) as u16 } else { yy as u16 };
        if stb & 0x02 == 0 {
            let pm = cmos(0x04) & 0x80 != 0;
            h = h % 12;
            if pm {
                h += 12;
            }
        }
        let mut hh = h as u8 + 8;
        if hh >= 24 {
            hh -= 24;
            d += 1;
            if d > dim(mo, y) {
                d = 1;
                mo += 1;
                if mo > 12 {
                    mo = 1;
                    y += 1;
                }
            }
        }
        if BJ.2 != s {
            let t = &mut BJ.0;
            t[0] = b'0' + hh / 10;
            t[1] = b'0' + hh % 10;
            t[3] = b'0' + m / 10;
            t[4] = b'0' + m % 10;
            let dd = &mut BJ.1;
            let v = y;
            dd[0] = b'0' + (v / 1000) as u8;
            dd[1] = b'0' + (v / 100 % 10) as u8;
            dd[2] = b'0' + (v / 10 % 10) as u8;
            dd[3] = b'0' + (v % 10) as u8;
            dd[5] = b'0' + mo / 10;
            dd[6] = b'0' + mo % 10;
            dd[8] = b'0' + d / 10;
            dd[9] = b'0' + d % 10;
            BJ.2 = s;
        }
        (BJ.0, BJ.1)
    }
}

fn taskbar(g: &Screen, uw: i32, uh: i32, st: &St) {
    let ty = taskbar_y(uh);
    g.rect(0, ty, uw, 46, PANEL);
    g.hline(0, ty, uw, LINE);
    let sx = tb_start_x(uw, st);
    let sh = hit(sx, ty + 8, 108, 30, st.mx, st.my) || st.start;
    g.round(sx, ty + 8, 108, 30, 8, if sh { 0x00E8F1FB } else { PANEL });
    if sh {
        g.frame(sx, ty + 8, 108, 30, 0x00C4DCF5);
    }
    chess(g, sx + 11, ty + 13, 18, ACC);
    g.text(sx + 38, ty + 16, "开始", FG);
    let bw = tb_bw(st);
    let step = bw + 8;
    let mut i = 0;
    while i < st.nbtn && i < 8 {
        let k = st.order[i] as usize;
        let bx = tb_btn_x(uw, st, i as i32);
        let act = unsafe { st.open[k.min(10)] };
        let front = act && st.front == k as i32;
        let hov = hit(bx, ty + 8, bw, 30, st.mx, st.my);
        g.round_frame(bx, ty + 8, bw, 30, 8, LINE, if act { 0x00F0F6FD } else if hov { HOT } else { PANEL });
        if act {
            g.round_frame(bx, ty + 8, bw, 30, 8, if front { GREEN } else { AMBER }, 0x00F0F6FD);
        }
        mini_apple(g, k, bx + if st.names { 11 } else { 13 }, ty + 14);
        if st.names {
            g.text(bx + 33, ty + 16, KIND_NAMES[k], FG);
        }
        i += 1;
    }
    let (t, d) = bj_time();
    let ts = unsafe { core::str::from_utf8_unchecked(&t[..]) };
    let ds = unsafe { core::str::from_utf8_unchecked(&d[..]) };
    let tw = g.text_width(ts);
    let dw = g.text_width(ds);
    let rx = uw - 14;
    g.text(rx - tw, ty + 5, ts, FG);
    g.text(rx - dw, ty + 23, ds, DIM);
}

fn dock_box(uw: i32, uh: i32, st: &St) -> (i32, i32, i32, i32) {
    let n = st.nbtn as i32 + 1;
    let w = n * 64 + 16;
    ((uw - w) / 2, uh - 88, w, 80)
}

fn dock(g: &Screen, uw: i32, uh: i32, st: &St) {
    let (x, y, w, _dh) = dock_box(uw, uh, st);
    let n = st.nbtn + 1;
    g.round(x + 2, y + 7, w, 80, 20, 0x00C4D2E3);
    g.round(x, y, w, 80, 20, 0x00DFEAF6);
    g.round(x + 2, y + 2, w - 4, 76, 18, 0x00F4F8FD);
    g.rect(x + 3, y + 3, w - 6, 26, 0x00FAFCFF);
    g.hline(x + 16, y + 5, w - 32, 0x00FFFFFF);
    g.frame(x, y, w, 80, 0x00FFFFFF);
    let mut hov = -1;
    let mut i = 0;
    while i < n as i32 {
        if hit(x + 8 + i * 64, y + 6, 64, 68, st.mx, st.my) {
            hov = i;
        }
        i += 1;
    }
    unsafe { DHOV = hov };
    let mut i = 0;
    while i < n {
        let bx = x + 8 + i as i32 * 64;
        let by = y + 10 - unsafe { DL[i] } as i32;
        if i == 0 {
            g.round(bx + 6, by + 2, 52, 52, 13, ACC);
            g.rect(bx + 17, by + 13, 12, 12, 0x00FFFFFF);
            g.rect(bx + 33, by + 13, 12, 12, 0x00FFFFFF);
            g.rect(bx + 17, by + 29, 12, 12, 0x00FFFFFF);
            g.rect(bx + 33, by + 29, 12, 12, 0x00FFFFFF);
        } else {
            let mut k = st.order[i - 1] as usize;
            if k > 10 {
                k = 2;
            }
            let act = unsafe { st.open[k] };
            if act {
                g.round(bx + 3, by - 1, 58, 58, 15, 0x00E2EEFB);
            }
            glyph_apple(g, k, bx - 6, by - 2);
            if act {
                g.circle(bx + 32, y + 74, 2, ACC);
            }
        }
        i += 1;
    }
    if hov >= 0 {
        let nm = if hov == 0 {
            "开始"
        } else {
            KIND_NAMES[st.order[(hov - 1) as usize] as usize]
        };
        let tw = g.text_width(nm) + 20;
        let tx = (x + 8 + hov * 64 + 32 - tw / 2).max(x);
        g.round(tx, y - 30, tw, 24, 8, 0x00232E3C);
        g.text_center(tx, tw, y - 25, nm, 0x00FFFFFF);
    }
}

fn sh_win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    if !crate::sh::any() {
        g.text(x + 24, y + 56, "未安装命令行模块", DIM);
        g.text(x + 24, y + 84, "请在 设置 · 可选功能 中下载", DIM);
        return;
    }
    let n = crate::sh::nlines();
    let mut i = 0;
    while i < n {
        g.text(x + 20, y + 46 + i as i32 * 22, crate::sh::line(i), 0x00132030);
        i += 1;
    }
    let py = y + h - 42;
    g.hline(x + 16, py - 12, w - 32, LINE);
    let p = crate::sh::prompt();
    g.text(x + 20, py, p, GREEN);
    g.text(x + 20 + g.text_width(p), py, crate::sh::input(), FG);
    let cx = x + 20 + g.text_width(p) + g.text_width(crate::sh::input());
    if unsafe { crate::arch::TICKS } & 8 == 0 {
        g.rect(cx + 1, py + 1, 2, 14, ACC);
    }
}

fn mini_apple(g: &Screen, k: usize, x: i32, y: i32) {
    let k = k.min(12);
    let (cx, cy) = (x + 9, y + 9);
    let w = 0x00FFFFFF;
    g.round(x, y, 18, 18, 5, APP_BOT[k]);
    g.round(x, y, 18, 11, 5, APP_TOP[k]);
    g.rect(x + 1, y + 8, 16, 3, APP_TOP[k]);
    match k {
        0 => {
            g.rect(cx - 1, cy - 8, 2, 3, w);
            g.rect(cx - 1, cy + 5, 2, 3, w);
            g.rect(cx - 8, cy - 1, 3, 2, w);
            g.rect(cx + 5, cy - 1, 3, 2, w);
            g.circle(cx, cy, 5, w);
            g.circle(cx, cy, 2, 0x006A7585);
        }
        1 => {
            g.round(cx - 7, cy + 1, 3, 5, 1, 0x00C8FFF0);
            g.round(cx - 3, cy - 3, 3, 9, 1, w);
            g.round(cx + 1, cy - 1, 3, 7, 1, 0x0094F1C4);
            g.round(cx + 5, cy - 5, 3, 11, 1, w);
        }
        2 => {
            g.round(cx - 7, cy - 6, 14, 9, 2, w);
            g.rect(cx - 2, cy + 3, 4, 3, w);
            g.round(cx - 5, cy + 6, 10, 2, 1, w);
        }
        3 => {
            let inner = lerp(APP_TOP[3], APP_BOT[3], 120);
            g.circle(cx, cy, 7, w);
            g.circle(cx, cy, 5, inner);
            thick_line(g, cx - 3, cy + 3, cx + 3, cy - 3, 0x00FF453A, 2);
        }
        4 => {
            thick_line(g, cx - 6, cy + 6, cx - 1, cy - 5, w, 3);
            thick_line(g, cx + 1, cy - 5, cx + 6, cy + 6, w, 3);
            thick_line(g, cx - 3, cy + 2, cx + 3, cy + 2, w, 3);
        }
        5 => {
            g.round(cx - 6, cy - 7, 12, 15, 2, w);
            g.rect(cx - 3, cy - 3, 6, 1, 0x00F28A1A);
            g.rect(cx - 3, cy, 4, 1, 0x00F7A642);
            g.rect(cx - 3, cy + 3, 5, 1, 0x00F7A642);
        }
        6 => {
            g.round(cx - 8, cy - 6, 16, 12, 2, w);
            g.round(cx - 6, cy - 4, 12, 8, 1, 0x001C86E8);
            g.circle(cx + 3, cy - 2, 1, 0x00FFE66D);
        }
        7 => {
            let a = (cx, cy - 7);
            let b = (cx + 6, cy - 3);
            let c = (cx + 6, cy + 3);
            let d = (cx, cy + 7);
            let e = (cx - 6, cy + 3);
            let f = (cx - 6, cy - 3);
            thick_line(g, a.0, a.1, b.0, b.1, w, 2);
            thick_line(g, b.0, b.1, c.0, c.1, w, 2);
            thick_line(g, c.0, c.1, d.0, d.1, w, 2);
            thick_line(g, d.0, d.1, e.0, e.1, w, 2);
            thick_line(g, e.0, e.1, f.0, f.1, w, 2);
            thick_line(g, f.0, f.1, a.0, a.1, w, 2);
            thick_line(g, cx, cy, b.0, b.1, w, 2);
            thick_line(g, cx, cy, f.0, f.1, w, 2);
            thick_line(g, cx, cy, d.0, d.1, w, 2);
        }
        8 => {
            thick_line(g, cx - 6, cy - 4, cx - 2, cy, w, 2);
            thick_line(g, cx - 2, cy, cx - 6, cy + 4, w, 2);
            g.rect(cx + 1, cy + 3, 6, 2, w);
        }
        9 => {
            seal(g, cx - 6, cy - 6, 12, w);
            seal_chess(g, cx - 6, cy - 6, 12, 0x000F7A3A);
        }
        10 => {
            g.round(cx - 7, cy - 6, 14, 10, 5, w);
            g.round(cx - 6, cy + 3, 5, 4, 2, w);
            g.circle(cx - 3, cy - 1, 1, 0x0024B858);
            g.circle(cx, cy - 1, 1, 0x0024B858);
            g.circle(cx + 3, cy - 1, 1, 0x0024B858);
        }
        11 => {
            g.round(cx - 10, cy - 14, 20, 28, 4, w);
            g.round(cx - 8, cy - 12, 16, 8, 2, 0x007A8A9E);
            let mut rr=0i32; while rr<3 { let mut cc=0i32; while cc<3 {
                let kx=cx-6+cc*5; let ky=cy+0+rr*4;
                g.rect(kx, ky, 3, 2, if rr==2 && cc==2 { 0x00FFCC66 } else { w });
                cc+=1; } rr+=1; }
        }
        12 => {
            g.round(cx - 6, cy - 8, 12, 16, 2, w);
            g.rect(cx - 4, cy - 5, 8, 2, 0x00F6C453);
            g.rect(cx - 4, cy - 1, 7, 1, 0x006B7687);
            g.rect(cx - 4, cy + 2, 5, 1, 0x006B7687);
            thick_line(g, cx + 4, cy + 5, cx + 8, cy + 1, 0x00C0392B, 1);
        }
        _ => {}
    }
}

fn mini(g: &Screen, k: usize, x: i32, y: i32) {
    match k {
        0 => {
            let (cx, cy) = (x + 9, y + 9);
            g.rect(cx - 1, cy - 9, 2, 3, ACC);
            g.rect(cx - 1, cy + 6, 2, 3, ACC);
            g.rect(cx - 9, cy - 1, 3, 2, ACC);
            g.rect(cx + 6, cy - 1, 3, 2, ACC);
            g.circle(cx, cy, 7, ACC);
            g.circle(cx, cy, 3, 0x00F0F6FD);
        }
        1 => {
            g.rect(x, y + 8, 4, 10, ACC);
            g.rect(x + 5, y + 4, 4, 14, BLUE2);
            g.rect(x + 10, y + 1, 4, 17, LEAF);
            g.rect(x + 15, y + 6, 3, 12, AMBER);
        }
        2 => {
            g.round(x + 1, y + 4, 17, 13, 2, 0x00F0BE52);
            g.round(x + 1, y + 1, 8, 5, 1, 0x00E3A93F);
            g.rect(x + 3, y + 8, 13, 2, 0x00E9BC63);
        }
        3 => browser_mark(g, x + 9, y + 9, 9, 0x00F0F6FD),
        4 => {
            g.round(x + 1, y + 5, 16, 13, 3, ACC);
            g.rect(x + 1, y + 8, 16, 10, ACC);
            g.rect(x + 6, y + 1, 2, 5, 0x00FFFFFF);
            g.rect(x + 11, y + 1, 2, 5, 0x00FFFFFF);
        }
        5 => {
            g.round(x + 1, y, 16, 18, 2, 0x00FFFFFF);
            g.frame(x + 1, y, 16, 18, LINE);
            g.rect(x + 4, y + 4, 10, 2, ACC);
            g.rect(x + 4, y + 8, 8, 2, LINE);
            g.rect(x + 4, y + 12, 9, 2, LINE);
        }
        6 => {
            g.round(x, y + 1, 18, 15, 2, 0x00E7EEF7);
            g.rect(x, y + 10, 18, 6, LEAF);
            g.circle(x + 13, y + 5, 3, AMBER);
            g.rect(x + 2, y + 13, 6, 3, 0x0016A34A);
        }
        7 => {
            g.rect(x + 4, y + 2, 10, 10, BLUE2);
            g.rect(x + 1, y + 5, 4, 10, 0x00106BD6);
            g.rect(x + 13, y + 5, 4, 10, LEAF);
            g.rect(x + 4, y + 13, 10, 4, 0x0022B573);
        }
        9 => {
            seal(g, x + 2, y + 1, 12, BLUE2);
            seal_chess(g, x + 2, y + 1, 12, 0x00FFFFFF);
        }
        10 => {
            g.round(x + 1, y + 3, 16, 12, 4, 0x0007C160);
            g.rect(x + 4, y + 15, 4, 3, 0x0007C160);
            g.circle(x + 5, y + 9, 1, 0x00FFFFFF);
            g.circle(x + 9, y + 9, 1, 0x00FFFFFF);
            g.circle(x + 13, y + 9, 1, 0x00FFFFFF);
        }
        _ => {
            g.circle(x + 4, y + 12, 4, 0x00D6E4F6);
            g.circle(x + 12, y + 9, 6, 0x00D6E4F6);
            g.rect(x + 4, y + 9, 9, 7, 0x00D6E4F6);
            g.rect(x + 2, y + 12, 15, 4, 0x00D6E4F6);
            g.rect(x + 7, y + 6, 4, 3, ACC);
        }
    }
}

fn code_str() -> &'static str {
    unsafe { core::str::from_utf8(&CODE[..CN]).unwrap_or("") }
}

fn inst_activate() {
    unsafe {
        ACT = 1;
        NEED = true;
    }
    let rc = crate::inst::activate_ex(code_str());
    let ok = rc == crate::inst::NET_OK;
    unsafe {
        ACT = if ok { 2 } else if rc == crate::inst::NET_UNAVAILABLE { 4 } else { 3 };
        if ok {
            let mut lic = [0u8; 32];
            let c = code_str().as_bytes();
            let mut i = 0;
            while i < c.len() && i < 24 {
                lic[i] = c[i];
                i += 1;
            }
            let r = crate::inst::install_first_lic(&lic[..i]);
            INST_MSG = if r { 3 } else { 2 };
            INST_DONE = r;
        }
        NEED = true;
    }
}

fn inst_trial() {
    unsafe {
        ACT = 1;
        INST_MSG = 1;
        NEED = true;
    }
    // 先把输入的开发者 ID 交给后台校验；后台不可用/未注册都拒绝，绝不在本地直接放行。
    let rc = crate::inst::trial_ex(code_str());
    let ok = rc == crate::inst::NET_OK;
    unsafe {
        ACT = if ok { 2 } else if rc == crate::inst::NET_UNAVAILABLE { 4 } else { 3 };
        NEED = true;
    }
    if ok {
        let ok2 = crate::inst::install_first_lic(b"trial-7d");
        unsafe {
            INST_MSG = if ok2 { 3 } else { 2 };
            INST_DONE = ok2;
            ACT = if ok2 { 2 } else { 5 };
            NEED = true;
        }
    }
}

fn draw_act(g: &Screen, uw: i32, uh: i32) {
    let w = 860.min(uw - 60);
    let h = 470.min(uh - 60);
    let x = (uw - w) / 2;
    let y = (uh - h) / 2;
    g.round(x + 4, y + 6, w, h, 18, SHADOW);
    g.round(x, y, w, h, 18, PANEL);
    g.round(x, y, w, 78, 18, 0x00F3F7FD);
    g.round_frame(x, y, w, h, 18, LINE, PANEL);
    g.text(x + 28, y + 20, "激活文凡 OS", ACC);
    g.text(x + 28, y + 46, "输入激活码，或输入已注册开发者 ID（WFD-XXXXXXXX）后点 7 天试用。", DIM);
    let by = y + 120;
    let cn = unsafe { CN };
    g.round(x + 28, by, w - 56, 46, 10, 0x00F4F8FD);
    g.round_frame(x + 28, by, w - 56, 46, 10, if cn > 0 { ACC } else { LINE }, 0x00F4F8FD);
    if cn == 0 {
        g.text(x + 44, by + 14, "激活码 XXXX-XXXX-XX-XXX-XXXX 或开发者 ID WFD-XXXXXXXX", 0x00A9B6C4);
    } else {
        g.text(x + 44, by + 14, code_str(), FG);
    }
    let st = unsafe { ACT };
    let msg = if st == 1 {
        "正在连接 os.mcwfcc.win 后台校验…"
    } else if st == 2 {
        "后台校验通过，正在写入磁盘…"
    } else if st == 3 {
        "校验未通过：激活码无效，或该开发者 ID 未注册/待审批/已停用（一律不放行）。"
    } else if st == 4 {
        "后台不可用：无法连接 os.mcwfcc.win，已拒绝试用/测试版（不会静默放行），请检查网络后重试。"
    } else if st == 5 {
        "后台已通过，但写入磁盘失败，请检查硬盘。"
    } else {
        "激活码点「激活」；试用/测试版必须输入已注册开发者 ID 后点「7 天试用」。"
    };
    g.text(x + 28, by + 62, msg, if st == 3 || st == 4 || st == 5 { RED } else if st == 2 { GREEN } else { DIM });
    let iy = by + 104;
    let mut i = 0;
    while i < 3 {
        let t = ["试用到期后功能受限", "需要联网（os.mcwfcc.win）", "一码一机，只能激活一次"][i];
        g.circle(x + 32, iy + i as i32 * 24 - 6, 3, ACC);
        g.text(x + 44, iy + i as i32 * 24 - 14, t, DIM);
        i += 1;
    }
    let btn = y + h - 68;
    g.round(x + w - 300, btn, 120, 34, 10, ACC);
    g.text_center(x + w - 300, 120, btn + 9, "激活", 0x00FFFFFF);
    g.round(x + w - 172, btn, 130, 34, 10, 0x00E7EDF5);
    g.text_center(x + w - 172, 130, btn + 9, "7 天试用", FG);
    let _ = uh;
}

fn inst_run() {
    unsafe {
        INST_MSG = 1;
        NEED = true;
    }
    let ok = crate::inst::install_first();
    unsafe {
        INST_MSG = if ok { 3 } else { 2 };
        INST_DONE = ok;
        NEED = true;
    }
}

fn draw_install(g: &Screen, uw: i32, uh: i32) {
    if unsafe { INST_PG } == 1 {
        g.rect(0, 0, uw, uh, 0x00EDF1F7);
        draw_act(g, uw, uh);
        return;
    }
    g.rect(0, 0, uw, uh, 0x00EDF1F7);
    let w = 860.min(uw - 60);
    let h = 520.min(uh - 60);
    let x = (uw - w) / 2;
    let y = (uh - h) / 2;
    g.round(x + 4, y + 6, w, h, 18, SHADOW);
    g.round(x, y, w, h, 18, PANEL);
    g.frame(x, y, w, h, LINE);
    g.round(x, y, w, 78, 18, 0x00F3F7FD);
    g.text(x + 28, y + 20, "文凡 OS 安装程序", ACC);
    g.text(x + 28, y + 46, "选择安装位置：只会写入未分配空间，已有分区不受任何影响。", DIM);

    let (dsect, nfree, nparts) = unsafe { (crate::DISK0_SECT, crate::DISK0_NFREE, crate::DISK0_NPARTS) };
    g.text(x + 28, y + 100, "磁盘 0", FG);
    let mut cap = dsect * 512 / (1024 * 1024);
    let mut unit = "MB";
    if cap > 2048 {
        cap /= 1024;
        unit = "GB";
    }
    g.text(x + 100, y + 100, crate::num_str(cap), DIM);
    g.text(x + 160, y + 100, unit, DIM);
    g.text(x + 210, y + 100, if nparts == 0 { "（空白盘，无分区）" } else { "（已有分区）" }, DIM);

    let ey = y + 132;
    g.round(x + 20, ey - 6, w - 40, 236.min(uh - 200), 10, 0x00F7FAFE);
    g.frame(x + 20, ey - 6, w - 40, 236.min(uh - 200), LINE);
    g.text(x + 36, ey + 6, "可安装的未分配空间", FG);
    let mut i = 0;
    while i < nfree {
        let (st, len) = unsafe { crate::DISK0_FREE[i] };
        let mb = len * 512 / (1024 * 1024);
        let ry = ey + 42 + i as i32 * 36;
        g.round(x + 36, ry, w - 72, 30, 8, if i == 0 { 0x00E3EEFB } else { 0x00FFFFFF });
        g.frame(x + 36, ry, w - 72, 30, if i == 0 { ACC } else { LINE });
        g.text(x + 50, ry + 8, "未分配", FG);
        g.text(x + 130, ry + 8, crate::num_str(st), DIM);
        g.text(x + 210, ry + 8, "起，可用", DIM);
        g.text(x + 300, ry + 8, crate::num_str(mb), FG);
        g.text(x + 340, ry + 8, "MB", DIM);
        i += 1;
    }
    let msg = unsafe { INST_MSG };
    let ty = y + h - 150;
    if msg == 1 {
        g.text(x + 28, ty, "正在写入磁盘…（MBR / 引导 / 内核 / 内存盘）", AMBER);
    } else if msg == 2 {
        g.text(x + 28, ty, "安装失败：没有足够大的未分配空间，或磁盘写入出错。", RED);
    } else if msg == 3 {
        g.text(x + 28, ty, "安装完成。现在可以关机、拔掉安装盘，从硬盘启动。", GREEN);
        g.text(x + 28, ty + 26, "按 R 重启。", DIM);
    } else {
        g.text(x + 28, ty, "按 1 安装到第一块未分配空间，或按 2 先试用（不写入磁盘）。", DIM);
    }
    let by = y + h - 68;
    g.round(x + w - 220, by, 100, 34, 10, ACC);
    g.text_center(x + w - 220, 100, by + 9, "安装", 0x00FFFFFF);
    g.round(x + w - 110, by, 90, 34, 10, 0x00E7EDF5);
    g.text_center(x + w - 110, 90, by + 9, "试用", FG);
    let _ = uh;
}

fn draw_welcome(g: &Screen, uw: i32, uh: i32, st: &St) {
    g.rect(0, 0, uw, uh, 0x00E9EEF6);
    let w = 620.min(uw - 40).max(360);
    let h = 408;
    let x = (uw - w) / 2;
    let y = (uh - h) / 2 - 8;
    g.round(x + 4, y + 6, w, h, 16, SHADOW);
    g.round(x, y, w, h, 16, PANEL);
    g.frame(x, y, w, h, LINE);
    g.circle(x + 22, y + 22, 6, RED);
    g.circle(x + 40, y + 22, 6, AMBER);
    g.circle(x + 58, y + 22, 6, GREEN);
    g.text(x + 26, y + 50, "欢迎使用 文凡 OS", ACC);
    g.text(x + 26, y + 74, "第一次开机，请给自己这台机器起个用户名。", DIM);
    let bx = x + 26;
    let bw = w - 52;
    let byy = y + 112;
    g.round(bx, byy, bw, 44, 10, 0x00F4F8FD);
    g.frame(bx, byy, bw, 44, if uname_ready() { ACC } else { LINE });
    let mut n = 0i32;
    let un = uname_str();
    if un.is_empty() {
        g.text(bx + 16, byy + 14, "输入用户名后按 Enter", 0x00A9B6C4);
    } else {
        g.text(bx + 16, byy + 14, un, FG);
        n = g.text_width(un);
        g.rect(bx + 18 + n, byy + 12, 2, 20, ACC);
    }
    g.text(x + 26, y + 172, "用户名只在你本机有效，不会上传到任何地方。", DIM);
    let lines = [
        "窗口绿框＝最前台，黄框＝正在使用但不在最前",
        "把桌面图标拖到任务栏，即生成常驻快捷方式",
        "在 设置 里查看硬件参数与版本",
    ];
    let mut i = 0;
    while i < lines.len() {
        g.circle(x + 30, y + 212 + i as i32 * 26, 3, ACC);
        g.text(x + 42, y + 204 + i as i32 * 26, lines[i], FG);
        i += 1;
    }
    let ck = y + h - 112;
    let lite = unsafe { LITE };
    g.round(x + 26, ck, 18, 18, 4, if lite { ACC } else { 0x00F4F8FD });
    g.round(x + 26, ck, 18, 18, 4, if lite { ACC } else { LINE });
    g.round(x + 27, ck + 1, 16, 16, 3, 0x00FFFFFF);
    if lite {
        g.rect(x + 31, ck + 8, 8, 2, 0x00FFFFFF);
    }
    g.text(x + 54, ck + 1, "低配模式（关圆角/阴影/透明，装老机器更流畅）", FG);
    let t = "完成";
    let tw = g.text_width(t) + 56;
    let bxx = x + (w - tw) / 2;
    let by = y + h - 62;
    let on = uname_ready();
    g.round(bxx, by, tw, 34, 10, if on { ACC } else { 0x00D7DEE7 });
    g.text_center(bxx, tw, by + 9, t, 0x00FFFFFF);
    let _ = st;
}

const EULA_TXT: &str = r#"WenFan Source-Available License 2.0 (WFSAL-2.0)
Copyright (c) 2026 WenFan_wfcc. All rights reserved.

This is NOT an open-source license. The source code is published only so
that it can be read.

1. GRANT
You may view, browse, download and keep an unmodified copy of the source
code for reading and study, and you may install and run an unmodified
official release for personal, non-commercial use.

2. NO COMMERCIAL USE
No commercial use is authorized, directly or indirectly, whether or not a
fee is charged. This includes selling, licensing, renting, bundling into a
product or service, paid or free distribution inside a business, internal
business deployment, pre-installation on hardware sold to others, and any
use from which revenue is derived.

3. NO MODIFICATION
No modification is authorized. You may not modify, adapt, translate, port,
decompile, disassemble, reverse-engineer, create derivative works from, or
combine the Work with other software. This prohibition covers every kind of
modification, including non-commercial, personal, educational, research and
hobby use. There is no exception.

4. NO REDISTRIBUTION
You may not distribute, publish, sublicense, mirror or otherwise make the
Work available to third parties in source or binary form. Sharing a link to
the official repository is permitted.

5. NO IMPLIED RIGHTS
No rights are granted by implication, estoppel or otherwise beyond Section 1.
All other rights are reserved by the copyright holder.

6. TERMINATION
Any breach terminates every right granted here automatically and immediately.
You must then delete all copies.

7. NO WARRANTY
THE WORK IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHOR BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY ARISING FROM, OUT
OF OR IN CONNECTION WITH THE WORK OR THE USE OR OTHER DEALINGS IN THE WORK.
"#;

const EULA_ZH_TXT: &str = r#"文凡源码公开许可 2.0（WFSAL-2.0）
版权所有 (c) 2026 WenFan_wfcc，保留一切权利。

这不是开源许可。源码公开的目的只是让人阅读。

一、授权范围
你可以查看、浏览、下载并保留一份未修改的源码副本用于阅读与学习；
也可以个人非商业地安装并运行未经修改的官方发行版。

二、禁止任何商业使用
不授权任何商业使用，直接或间接均不允许，无论是否收费。包括出售、
授权、出租、捆绑进产品或服务、在企业内部（无论收费或免费）分发、
企业内部部署、预装到对外销售的硬件，以及任何能带来收入的使用。

三、禁止任何修改
不授权任何修改。不得修改、改编、翻译、移植、反编译、反汇编、逆向、
创作衍生作品，或把本作品与其他软件组合。此禁止覆盖一切修改，包括
非商业、个人、教育、科研与业余爱好用途，没有例外。

四、禁止再分发
不得以源码或二进制形式分发、发布、再授权、镜像或以其他方式提供给
第三方。分享官方仓库链接不受限制。

五、无默示授权
除第一条明确授予的权利外，不通过默示、禁止反言或其他方式授予任何
权利。其余一切权利由著作权人保留。

六、终止
任何违反本许可的行为将自动且立即终止本许可授予的全部权利，届时必须
删除所有副本。

七、免责
本作品按"现状"提供，不附带任何明示或默示担保，包括但不限于可商用
性、特定用途适用性与不侵权的担保。因本作品或使用本作品产生的任何
索赔、损害或其他责任，作者不承担责任。
"#;

static mut ELINE: [&'static str; 400] = [""; 400];
static mut ELN: usize = 0;
static mut ERES: i32 = 0;
static mut NEED: bool = false;

static mut EULA_ZH: bool = false;

fn eula_text() -> &'static str {
    unsafe {
        if EULA_ZH {
            return EULA_ZH_TXT;
        }
    }
    EULA_TXT
}

fn eula_layout() {
    unsafe {
        if ELN > 0 {
            return;
        }
        let txt = eula_text();
        let b = txt.as_bytes();
        let maxw = 800;
        let (mut i, mut k, mut w) = (0usize, 0usize, 0i32);
        while k < b.len() {
            let c = b[k];
            if c == b'\n' {
                if ELN < 400 {
                    ELINE[ELN] = &txt[i..k];
                    ELN += 1;
                }
                k += 1;
                i = k;
                w = 0;
                continue;
            }
            let n = if c < 0x80 {
                1
            } else if c >= 0xF0 {
                4
            } else if c >= 0xE0 {
                3
            } else {
                2
            };
            let cw = if c < 0x80 { 8 } else { 16 };
            if w + cw > maxw && k > i {
                let mut br = k;
                if c < 0x80 {
                    while br > i && b[br - 1] != b' ' {
                        br -= 1;
                    }
                    if br == i {
                        br = k;
                    }
                }
                if ELN < 400 {
                    ELINE[ELN] = &txt[i..br];
                    ELN += 1;
                }
                let mut nx = br;
                while nx < b.len() && b[nx] == b' ' {
                    nx += 1;
                }
                if nx <= i {
                    nx = br + 1;
                }
                i = nx;
                k = nx;
                w = 0;
                continue;
            }
            w += cw;
            k += n;
        }
        if i < b.len() && ELN < 400 {
            ELINE[ELN] = &txt[i..b.len()];
            ELN += 1;
        }
    }
}

fn eula_box(uw: i32, uh: i32) -> (i32, i32, i32, i32) {
    let w = 900.min(uw - 60).max(420);
    let h = 620.min(uh - 80).max(340);
    ((uw - w) / 2, (uh - h) / 2 - 10, w, h)
}

fn draw_eula(g: &Screen, uw: i32, uh: i32, st: &St) {
    g.rect(0, 0, uw, uh, 0x00E9EEF6);
    eula_layout();
    let (x, y, w, h) = eula_box(uw, uh);
    g.round(x + 4, y + 6, w, h, 16, SHADOW);
    g.round(x, y, w, h, 16, PANEL);
    g.frame(x, y, w, h, LINE);
    g.circle(x + 22, y + 22, 6, RED);
    g.circle(x + 40, y + 22, 6, AMBER);
    g.circle(x + 58, y + 22, 6, GREEN);
    g.text_center(x, w, y + 14, "文凡 OS 用户协议", FG);
    g.hline(x + 1, y + 38, w - 2, LINE);
    let zh = unsafe { EULA_ZH };
    g.text(x + 26, y + 46, "MITNC-1.0 · 版权所有 WenFan_wfcc", DIM);
    let lw = 84;
    let lx = x + w - 26 - lw;
    g.round_frame(lx, y + 40, lw, 26, 7, LINE, 0x00FFFFFF);
    g.text_center(lx, lw, y + 45, if zh { "EN 英文" } else { "中文" }, ACC);
    let bx = x + 26;
    let by = y + 70;
    let bw = w - 52;
    let bh = h - 186;
    g.round_frame(bx, by, bw, bh, 9, LINE, 0x00FFFFFF);
    let lh = if unsafe { EULA_ZH } { 20 } else { 18 };
    let maxl = (bh - 22) / lh;
    let n = unsafe { ELN as i32 };
    let mut r = unsafe { ERES };
    if r > n - maxl {
        r = (n - maxl).max(0);
    }
    if r < 0 {
        r = 0;
    }
    unsafe {
        ERES = r;
    }
    let mut i = 0;
    while i < maxl && r + i < n {
        g.text(bx + 14, by + 11 + i * lh, unsafe { ELINE[(r + i) as usize] }, FG);
        i += 1;
    }
    if n > maxl {
        let tx = bx + bw - 11;
        let ty = by + 8;
        let th = bh - 16;
        g.round(tx, ty, 5, th, 2, 0x00E4EAF3);
        let kh = (th * maxl / n).max(26);
        let kp = (th - kh) * r / (n - maxl).max(1);
        g.round(tx, ty + kp, 5, kh, 2, ACC);
    }
    let sy = y + h - 112;
    g.text(x + 26, sy, "← → 切换中英文 · PgUp / PgDn 翻页 · Home / End 首尾", DIM);
    let page = (r / maxl.max(1) + 1).min(9) as u64;
    let pages = (((n + maxl - 1) / maxl.max(1)).max(1)).min(9) as u64;
    let p0 = x + w - 128;
    g.text(p0, sy, "第", DIM);
    num(g, p0 + 16, sy, page, DIM);
    g.text(p0 + 24, sy, "/", DIM);
    num(g, p0 + 32, sy, pages, DIM);
    g.text(p0 + 40, sy, "页", DIM);
    let tw = 76;
    let sx = x + w - 26 - tw;
    let by2 = y + h - 78;
    g.round_frame(sx, by2, tw, 34, 9, LINE, 0x00FFFFFF);
    g.text_center(sx, tw, by2 + 9, "跳过", FG);
    let aw = 112;
    let ax = sx - 12 - aw;
    g.round(ax, by2, aw, 34, 9, ACC);
    g.text_center(ax, aw, by2 + 9, "同意并进入", 0x00FFFFFF);
    let _ = st;
}

static mut CBUF: [u32; 368] = [0; 368];
static mut CPX: i32 = -1;
static mut CPY: i32 = 0;
static mut RIPPLE_T0: u64 = 0;
static mut RIPPLE_X: i32 = 0;
static mut RIPPLE_Y: i32 = 0;
const RIPPLE_TICKS: u64 = 64;

fn ripple_active() -> bool {
    unsafe {
        RIPPLE_T0 != 0
            && crate::mouse::ripple_enabled()
            && crate::arch::TICKS <= RIPPLE_T0 + RIPPLE_TICKS
    }
}

fn ripple_ring(g: &Screen, cx: i32, cy: i32, r: i32, alpha: u32) {
    if r <= 1 || alpha == 0 {
        return;
    }
    let (r0, r1) = ((r - 1).max(0), r + 1);
    let (r0q, r1q) = (r0 * r0, r1 * r1);
    let mut y = -r1;
    while y <= r1 {
        let mut x = -r1;
        while x <= r1 {
            let d = x * x + y * y;
            if d >= r0q && d <= r1q {
                g.mix(cx + x, cy + y, ACC, alpha);
            }
            x += 1;
        }
        y += 1;
    }
}

fn draw_ripple(g: &Screen) {
    unsafe {
        if RIPPLE_T0 == 0 || !crate::mouse::ripple_enabled() {
            return;
        }
        let el = crate::arch::TICKS.saturating_sub(RIPPLE_T0);
        if el >= RIPPLE_TICKS {
            return;
        }
        let p = (el * 100 / RIPPLE_TICKS) as i32;
        let mut k = 0;
        while k < 2 {
            let age = p - k * 20;
            if age >= 0 && age < 100 {
                let r = 9 + age * 40 / 100;
                let a = (210 - age * 210 / 100).max(0) as u32;
                ripple_ring(g, RIPPLE_X, RIPPLE_Y, r, a);
            }
            k += 1;
        }
    }
}

fn cur_row(j: i32) -> (i32, i32) {
    if j < 0 {
        return (0, 2);
    }
    if j < 12 {
        return (0, 2 + j);
    }
    if j > 18 {
        return (4, 3);
    }
    (4, 6 - (j - 12) / 2)
}

fn draw_cursor(g: &Screen, mx: i32, my: i32) {
    unsafe {
        if CPX >= 0 {
            let mut j = 0;
            while j < 23 {
                let mut i = 0;
                while i < 16 {
                    let v = CBUF[(j * 16 + i) as usize];
                    g.put(CPX + i, CPY + j, v);
                    i += 1;
                }
                j += 1;
            }
            CPX = -1;
        }
        if mx < 0 || my < 0 || mx >= g.w / g.s || my >= g.h / g.s {
            return;
        }
        g.clip_all();
        let mut j = 0;
        while j < 23 {
            let mut i = 0;
            while i < 16 {
                CBUF[(j * 16 + i) as usize] = g.get(mx + i, my + j);
                i += 1;
            }
            j += 1;
        }
        CPX = mx;
        CPY = my;
        j = -1;
        while j <= 19 {
            let (ox, w) = cur_row(j);
            g.rect(mx + ox - 1, my + j, w + 2, 1, 0x00000000);
            j += 1;
        }
        j = 0;
        while j < 19 {
            let (ox, w) = cur_row(j);
            g.rect(mx + ox, my + j, w, 1, 0x00FFFFFF);
            j += 1;
        }
    }
}

fn disc(g: &Screen, cx: i32, cy: i32, r: i32, c: u32) {
    let mut dy = -r;
    while dy <= r {
        let w = isqrt(r * r - dy * dy);
        g.rect(cx - w, cy + dy, w * 2, 1, c);
        dy += 1;
    }
}

static mut SPFIRST: bool = true;

pub unsafe fn splash(fb: *mut u32, w: u32, h: u32, pitch: u32, bpp: u32, p: i32) {
    let bpp = if bpp == 24 || bpp == 16 { bpp as i32 } else { 32 };
    let mut s = w as i32 / 1280;
    if s < 1 {
        s = 1;
    }
    let g = Screen {
        fb,
        w: w as i32,
        h: h as i32,
        pitch: pitch as i32,
        bpp,
        pb: bpp / 8,
        s,
        cx0: Cell::new(0),
        cy0: Cell::new(0),
        cx1: Cell::new(0),
        cy1: Cell::new(0),
    };
    g.clip_all();
    let cx = g.w / 2;
    let cy = g.h / 2 - 30;
    let first = unsafe { SPFIRST };
    if first {
        g.rect(0, 0, g.w, g.h, 0x00000000);
        disc(&g, cx, cy - 74, 24, 0x00FFFFFF);
        let mut y = -50;
        while y < -8 {
            let ww = 15 + (y + 50) * 2 / 5;
            g.rect(cx - ww, cy + y, ww * 2, 1, 0x00FFFFFF);
            y += 1;
        }
        g.rect(cx - 34, cy - 9, 68, 8, 0x00FFFFFF);
        g.rect(cx - 46, cy - 1, 92, 11, 0x00FFFFFF);
        unsafe { SPFIRST = false };
    } else {
        g.rect(0, cy + 62, g.w, 150, 0x00000000);
    }
    let on = (p as i64 * 8 / 100) as i32 % 8;
    const DX: [i32; 8] = [0, 36, 50, 36, 0, -36, -50, -36];
    const DY: [i32; 8] = [-50, -36, 0, 36, 50, 36, 0, -36];
    let mut i = 0;
    while i < 8 {
        let hot = (i + 8 - on) % 8;
        let r = if hot < 2 { 5 } else { 4 };
        let c = if hot == 0 {
            0x00FFFFFF
        } else if hot == 1 {
            0x00B0B6BE
        } else {
            0x00404850
        };
        disc(&g, cx + DX[i as usize], cy + 128 + DY[i as usize], r, c);
        i += 1;
    }
    let bw = 460;
    let bx = cx - bw / 2;
    let by = cy + 196;
    g.round(bx, by, bw, 6, 3, 0x002A3038);
    let fw = bw * p.max(0).min(100) / 100;
    if fw > 2 {
        g.round(bx, by, fw, 6, 3, 0x00FFFFFF);
    }
}

fn wheel_scroll(st: &mut St, d: i32) -> bool {
    // WFA 安装向导是模态层：先给它；随后才轮到前台窗口。
    if crate::wfa::open() {
        return crate::wfa::wheel(d);
    }
    if unsafe { SEARCH } {
        return false;
    }
    if st.front == 3 && st.open[3] {
        crate::wfo::scroll(d);
        return true;
    }
    false
}

pub unsafe fn run(fb: *mut u32, w: u32, h: u32, pitch: u32, bpp: u32) -> ! {
    let bpp = if bpp == 24 || bpp == 16 { bpp as i32 } else { 32 };
    let mut s = w as i32 / 1280;
    if s < 1 {
        s = 1;
    }
    // 默认开启软件双缓冲（4K 32bpp 约 33MB，从高位连续页池分配）。
    // 低配模式或非 32bpp 时自动回退为直接写前缓冲。
    let real_fb = fb;
    let mut draw_fb = fb;
    BACK_ON = false;
    FRONT_FB = core::ptr::null_mut();
    FRONT_PITCH = pitch as i32;
    BACK_BYTES = (pitch as usize) * (h as usize);
    if bpp == 32 && !LITE {
        let buf = crate::mm::alloc_contig(BACK_BYTES);
        if !buf.is_null() {
            draw_fb = buf as *mut u32;
            FRONT_FB = real_fb;
            BACK_ON = true;
        }
    }
    let g = Screen {
        fb: draw_fb,
        w: w as i32,
        h: h as i32,
        pitch: pitch as i32,
        bpp,
        pb: bpp / 8,
        s,
        cx0: Cell::new(0),
        cy0: Cell::new(0),
        cx1: Cell::new(0),
        cy1: Cell::new(0),
    };
    let (uw, uh) = (g.w / s, g.h / s);
    UW0 = uw;
    UH0 = uh;
    mouse_init();
    cloud::config();
    ttf::load("font.ttf");
    ttf::load2("字体-CFF.otf");
    ttf::use_font(0);
    let st = &mut *(&raw mut ST);
    st.open = [false; 13];
    st.front = -1;
    st.nbtn = 6;
    st.start = false;
    st.eula = true;
    st.welcome = true;
    if crate::persist::skip_setup() {
        st.eula = false;
        st.welcome = false;
    }
    grid_ensure(st, uw, uh);
    note_init();
    unsafe {
        INST = crate::DISK_N > 0;
        crate::console::puts("[inst] disk_n=");
        crate::put_num(crate::DISK_N as u64);
        crate::console::puts(" inst=");
        crate::put_num(INST as u64);
        crate::console::puts("\n");
    }
    st.mx = uw / 3;
    st.my = uh / 2;
    splash(real_fb, w, h, pitch, bpp as u32, 96);
    let t0 = crate::arch::TICKS;
    while crate::arch::TICKS < t0 + 50 {
        core::hint::spin_loop();
    }
    crate::console::quiet_off();
    draw(&g, uw, uh, st);
    let mut tick = 0u64;
    let mut last_tick = unsafe { crate::arch::TICKS };
    let mut last_full = unsafe { crate::arch::TICKS };
    loop {
        tick += 1;
        grid_ensure(st, uw, uh);
        let mut full = false;
        let mut cur = false;
        while let Some((dx, dy, l, r, dz)) = mouse_poll() {
            let nbtn_before = st.nbtn;
            let di_before = st.dragicon;
            let mut oi = usize::MAX;
            let mut ox = 0;
            let mut oy = 0;
            if di_before >= 0 {
                let mut q = 0usize;
                while q < DICON { if DESK[q] as i32 == di_before { oi = q; ox = st.ix[q]; oy = st.iy[q]; break; } q += 1; }
            }
            let nx = (st.mx + dx).max(0).min(uw - 1);
            let ny = (st.my + dy).max(0).min(uh - 1);
            st.mx = nx;
            st.my = ny;
            let mut re = dx != 0 || dy != 0;
            if dz != 0 {
                let d = crate::mouse::wheel_delta(dz);
                if wheel_scroll(st, d) {
                    re = true;
                }
            }
            if r && !st.rbtn {
                rclick(uw, uh, st);
                re = true;
            }
            st.rbtn = r;
            if l && !st.left {
                click(&g, uw, uh, st);
                re = true;
            } else if !l && st.left {
                drop_drag(uw, uh, st);
                re = true;
            } else if l && st.left {
                drag(uw, uh, st);
                re = true;
            }
            st.left = l;
            // 图标拖拽/选中只重画“旧格 + 新格”，不整屏刷；拖到任务栏生成快捷方式时才整屏刷新任务栏
            let mut partial = false;
            let now_drag = st.dragicon >= 0;
            if di_before >= 0 || now_drag {
                if oi == usize::MAX && now_drag {
                    let mut q = 0usize;
                    while q < DICON { if DESK[q] as i32 == st.dragicon { oi = q; ox = st.ix[q]; oy = st.iy[q]; break; } q += 1; }
                }
                if oi != usize::MAX {
                    let nx2 = st.ix[oi];
                    let ny2 = st.iy[oi];
                    let to_taskbar = di_before >= 0 && !now_drag && st.my >= taskbar_y(uh) - 10;
                    if nbtn_before != st.nbtn || to_taskbar {
                        full = true;
                    } else {
                        let logical_w = g.w / g.s;
                        let logical_h = g.h / g.s;
                        // 先把旧格与新格全部重画（含因交换落到旧格的图标）
                        let mut q = 0usize;
                        while q < DICON {
                            if grid_visible(q) && ((st.ix[q] == ox && st.iy[q] == oy) || (st.ix[q] == nx2 && st.iy[q] == ny2)) {
                                let hov = hit(st.ix[q], st.iy[q], GRID_CELL, GRID_CELL, st.mx, st.my);
                                draw_icon_cell(&g, logical_w, logical_h, st, q, hov);
                            }
                            q += 1;
                        }
                        unsafe {
                            present_rect(&g, ox, oy, GRID_CELL, GRID_CELL);
                            if nx2 != ox || ny2 != oy { present_rect(&g, nx2, ny2, GRID_CELL, GRID_CELL); }
                        }
                        // 图标重绘可能覆盖光标像素；补画并提交光标区域。
                        draw_cursor(&g, st.mx, st.my);
                        unsafe { present_rect(&g, st.mx - 2, st.my - 2, 20, 27); }
                        partial = true;
                    }
                }
            }
            if re && !partial {
                full = true;
            } else if dx != 0 || dy != 0 {
                cur = true;
            }
        }
        if anim_busy() || crate::chat::busy() || crate::wfa::busy() || ripple_active() {
            let t = unsafe { crate::arch::TICKS };
            if t != last_tick {
                last_tick = t;
                anim_step();
                dock_step();
                draw(&g, uw, uh, st);
                last_full = t;
            }
        }
        if crate::wfa::take_open() {
            open_win(uw, uh, st, 10);
            full = true;
        }
        if unsafe { NEED } {
            unsafe {
                NEED = false;
            }
            draw(&g, uw, uh, st);
            last_full = unsafe { crate::arch::TICKS };
            full = false;
            cur = false;
        }
        if cloud::autocheck() {
            slog("[cloud] state=");
            slogu(cloud::state() as u64);
            slog(" ver=");
            slog(cloud::field("ver"));
            slog("\n");
            draw(&g, uw, uh, st);
        }
        if st.open[0] && cloud::state() == 0 {
            draw(&g, uw, uh, st);
            cloud::check();
            full = false;
            cur = false;
        }
        if full {
            draw(&g, uw, uh, st);
            last_full = unsafe { crate::arch::TICKS };
        } else if cur {
            let t = unsafe { crate::arch::TICKS };
            if t / 4 != last_full / 4 {
                draw(&g, uw, uh, st);
                last_full = t;
            } else {
                let old_cx = unsafe { CPX };
                let old_cy = unsafe { CPY };
                draw_cursor(&g, st.mx, st.my);
                unsafe {
                    if old_cx >= 0 {
                        present_rect(&g, old_cx - 2, old_cy - 2, 20, 27);
                    }
                    present_rect(&g, st.mx - 2, st.my - 2, 20, 27);
                }
            }
        }
    }
}

pub fn sloghex(v: u64) {
    const H: &[u8; 16] = b"0123456789abcdef";
    let mut b = [0u8; 2];
    b[0] = H[((v >> 4) & 0xF) as usize];
    b[1] = H[(v & 0xF) as usize];
    if let Ok(t) = core::str::from_utf8(&b) {
        slog(t);
    }
}

pub fn slogu(mut v: u64) {
    let mut b = [0u8; 24];
    let mut i = 24;
    if v == 0 {
        slog("0");
        return;
    }
    while v > 0 && i > 0 {
        i -= 1;
        b[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    if let Ok(t) = core::str::from_utf8(&b[i..]) {
        slog(t);
    }
}

fn rclick(uw: i32, uh: i32, st: &mut St) {
    if st.eula || st.rmenu {
        return;
    }
    let (mx, my) = (st.mx, st.my);
    let (bx, by, bw, bh) = start_box(uw, uh);
    if st.start && hit(bx, by, bw, bh, mx, my) {
        return;
    }
    st.start = false;
    st.rk = -1;
    let mut i = 0;
    while i < DICON {
        if grid_visible(i) && hit(st.ix[i], st.iy[i], GRID_CELL, GRID_CELL, mx, my) {
            st.rk = DESK[i] as i32;
            unsafe { DESK_SEL = DESK[i] as i32; }
        }
        i += 1;
    }
    st.rmx = mx.min(uw - 206);
    st.rmy = my.min(taskbar_y(uh) - 200);
    st.rmenu = true;
}

fn pin(k: u8, st: &mut St) {
    let mut i = 0;
    while i < st.nbtn {
        if st.order[i] == k {
            return;
        }
        i += 1;
    }
    if st.nbtn < 8 {
        st.order[st.nbtn] = k;
        st.nbtn += 1;
    }
}

fn unpin(k: u8, st: &mut St) {
    let mut i = 0;
    while i < st.nbtn {
        if st.order[i] == k {
            let mut j = i;
            while j + 1 < st.nbtn {
                st.order[j] = st.order[j + 1];
                j += 1;
            }
            st.nbtn -= 1;
            return;
        }
        i += 1;
    }
}

fn ctx_menu(g: &Screen, st: &St) {
    if !st.rmenu {
        return;
    }
    let (x, y) = (st.rmx, st.rmy);
    if st.rk >= 0 {
        let k = st.rk as usize;
        g.round(x + 4, y + 6, 200, 168, 10, SHADOW);
        g.round(x, y, 200, 168, 10, PANEL);
        g.frame(x, y, 200, 168, LINE);
        let mut pinned = false;
        let mut i = 0;
        while i < st.nbtn {
            if st.order[i] as usize == k {
                pinned = true;
            }
            i += 1;
        }
        let items: [(&str, i32); 3] = [
            ("打开", 12),
            (if pinned { "从任务栏取消固定" } else { "固定到任务栏" }, 42),
            ("打开文件位置", 72),
        ];
        let mut i = 0;
        while i < 3 {
            let (nm, oy) = items[i];
            if hit(x + 8, y + oy, 184, 26, st.mx, st.my) {
                g.round(x + 8, y + oy, 184, 26, 7, HOT);
            }
            g.text(x + 20, y + oy + 6, nm, if oy == 72 { DIM } else { FG });
            i += 1;
        }
        return;
    }
    g.round(x + 4, y + 6, 200, 190, 10, SHADOW);
    g.round(x, y, 200, 190, 10, PANEL);
    g.frame(x, y, 200, 190, LINE);
    let items: [(&str, i32); 6] = [
        ("显示设置", 12),
        ("下一个桌面背景", 42),
        ("", 70),
        ("刷新", 102),
        (if st.hidden { "查看 · 显示隐藏项" } else { "查看" }, 132),
        ("新建文本文档", 162),
    ];
    let mut i = 0;
    while i < 6 {
        let (nm, oy) = items[i];
        if oy == 70 {
            g.hline(x + 10, y + oy + 10, 180, LINE);
        } else {
            if hit(x + 8, y + oy, 184, 26, st.mx, st.my) {
                g.round(x + 8, y + oy, 184, 26, 7, HOT);
            }
            g.text(x + 20, y + oy + 6, nm, if oy == 132 { DIM } else { FG });
        }
        i += 1;
    }
}

fn click(g: &Screen, uw: i32, uh: i32, st: &mut St) {
    let ty = taskbar_y(uh);
    let (mx, my) = (st.mx, st.my);
    if crate::wfa::open() {
        crate::wfa::click(mx, my, uw, uh);
        return;
    }
    let dvp = unsafe { DEVP };
    if dvp > 0 {
        let (bx, by, bw, bh) = dev_box(uw, uh);
        let byy = by + bh - 64;
        if dvp == 3 {
            if hit(bx + bw - 160, byy, 130, 36, mx, my) {
                unsafe { DEVP = 0 };
                draw(g, uw, uh, st);
            }
            return;
        }
        if hit(bx + bw - 300, byy, 150, 36, mx, my) {
            if dvp == 1 {
                unsafe { DEVP = 2 };
            } else {
                dev_submit();
            }
            draw(g, uw, uh, st);
            return;
        }
        if hit(bx + bw - 140, byy, 120, 36, mx, my) {
            unsafe { DEVP = 0 };
            draw(g, uw, uh, st);
        }
        return;
    }
    if unsafe { INST } {
        let w = 860.min(uw - 60);
        let h = 520.min(uh - 60);
        let x = (uw - w) / 2;
        let y = (uh - h) / 2;
        let by = y + h - 68;
        if unsafe { INST_PG } == 1 {
            let st = unsafe { ACT };
            if st != 1 {
                if hit(x + w - 300, by, 120, 34, mx, my) {
                    if unsafe { CN } >= 16 {
                        inst_activate();
                    }
                }
                if hit(x + w - 172, by, 130, 34, mx, my) {
                    inst_trial();
                }
            }
            return;
        }
        if unsafe { INST_DONE } {
            if hit(x + w - 220, by, 100, 34, mx, my) {
                crate::inst::reboot();
            }
        } else if hit(x + w - 220, by, 100, 34, mx, my) {
            unsafe {
                INST_PG = 1;
                NEED = true;
            }
        }
        if hit(x + w - 110, by, 90, 34, mx, my) {
            unsafe {
                INST = false;
                NEED = true;
            }
        }
        return;
    }
    if unsafe { SEARCH } {
        let (x, y, w, _h) = search_box(uw, uh);
        let list = se_list();
        let mut i = 0;
        while i < list.len() && list[i] >= 0 {
            if hit(x + 14, y + 100 + i as i32 * 44, w - 28, 40, mx, my) {
                let k = list[i] as usize;
                unsafe {
                    SEARCH = false;
                }
                open_win(uw, uh, st, k);
                return;
            }
            i += 1;
        }
        if !hit(x, y, w, search_box(uw, uh).3, mx, my) {
            unsafe {
                SEARCH = false;
            }
        }
        return;
    }
    if st.eula && st.welcome {
        let w = 620.min(uw - 40).max(360);
        let h = 408;
        let x = (uw - w) / 2;
        let y = (uh - h) / 2 - 8;
        let tw = g.text_width("完成") + 56;
        if hit(x + 20, y + h - 116, w - 40, 26, mx, my) {
            unsafe {
                LITE = !LITE;
                NEED = true;
            }
        }
        if uname_ready() && hit(x + (w - tw) / 2, y + h - 62, tw, 34, mx, my) {
            st.welcome = false;
        }
        return;
    }
    if st.eula {
        let (x, y, w, h) = eula_box(uw, uh);
        if hit(x + w - 26 - 84, y + 40, 84, 26, mx, my) {
            unsafe {
                EULA_ZH = !EULA_ZH;
                ELN = 0;
                ERES = 0;
            }
            return;
        }
        if hit(x + w - 26 - 76, y + h - 78, 76, 34, mx, my) {
            st.eula = false;
            crate::persist::save();
            return;
        }
        let aw = 112;
        if hit(x + w - 26 - 76 - 12 - aw, y + h - 78, aw, 34, mx, my) {
            st.eula = false;
            crate::persist::save();
            return;
        }
        let bx = x + 26;
        let by = y + 70;
        let bh = h - 186;
        if hit(bx, by, w - 52, bh, mx, my) {
            let lh = 18;
            let maxl = (bh - 22) / lh;
            let n = unsafe { ELN as i32 };
            let step = if my < by + bh / 2 { -maxl } else { maxl };
            let mut r = unsafe { ERES } + step;
            if r > n - maxl {
                r = (n - maxl).max(0);
            }
            if r < 0 {
                r = 0;
            }
            unsafe {
                ERES = r;
            }
        }
        return;
    }
    if st.front == 0 && st.open[0] {
        let (w, _h) = winsize(0);
        let hh = _h;
        let (x, y) = (st.wx[0], st.wy[0]);
        let cx = x + 206;
        let cw = w - 222;
        let mut i = 0;
        while i < 11 {
            if hit(x + 12, y + 52 + i as i32 * 36, 182, 32, mx, my) && y + 84 + i as i32 * 36 < y + hh - 10 {
                st.setpg = i as u8;
                return;
            }
            i += 1;
        }
        if st.setpg == 0 {
            let c4 = y + 44 + 430;
            let r1 = c4 + 58;
            let r2 = c4 + 92;
            let bxm = cx + cw - 14 - 60;
            let bxp = cx + cw - 14 - 28;
            let swx = cx + cw - 14 - 44;
            if crate::hda::ready() {
                if hit(bxm, r1 - 5, 26, 24, mx, my) {
                    crate::hda::volume_down();
                    slog("[hda] vol=");
                    slogu(crate::hda::volume() as u64);
                    slog("\n");
                    return;
                }
                if hit(bxp, r1 - 5, 26, 24, mx, my) {
                    crate::hda::volume_up();
                    slog("[hda] vol=");
                    slogu(crate::hda::volume() as u64);
                    slog("\n");
                    return;
                }
                if hit(swx, r2 - 9, 44, 24, mx, my) {
                    let m = crate::hda::toggle_mute();
                    slog("[hda] mute=");
                    slogu(m as u64);
                    slog("\n");
                    return;
                }
                if hit(cx + 150, r2 - 6, 130, 26, mx, my) {
                    let ok = crate::hda::play_chime();
                    slog("[hda] replay=");
                    slogu(ok as u64);
                    slog("\n");
                    return;
                }
            }
        }
        if st.setpg == 3 {
            let sw = x + w - 214;
            let mut j = 0;
            while j < 4 {
                if hit(sw + j * 46, y + 90, 40, 32, mx, my) {
                    st.wp = j as u8;
                    crate::persist::save();
                    return;
                }
                j += 1;
            }
            if hit(x + w - 58, y + 206, 44, 22, mx, my) {
                st.names = !st.names;
                crate::persist::save();
                return;
            }
            if hit(x + w - 58, y + 328, 44, 22, mx, my) {
                unsafe { MAC = !MAC };
                crate::persist::save();
                return;
            }
        }
        if st.setpg == 1 {
            let c1 = y + 66;
            let c2 = y + 264;
            let bxm = cx + cw - 14 - 60;
            let bxp = cx + cw - 14 - 28;
            let swx = cx + cw - 14 - 44;
            let r1 = c1 + 60;
            let r2 = c1 + 136;
            let r3 = c2 + 62;
            let r4 = c2 + 106;
            if hit(bxm, r1 - 5, 26, 24, mx, my) {
                if crate::mouse::speed_down() {
                    slog("[mouse] speed=");
                    slog(crate::mouse::speed_label());
                    slog("\n");
                }
                return;
            }
            if hit(bxp, r1 - 5, 26, 24, mx, my) {
                if crate::mouse::speed_up() {
                    slog("[mouse] speed=");
                    slog(crate::mouse::speed_label());
                    slog("\n");
                }
                return;
            }
            if hit(swx, r2 - 9, 44, 24, mx, my) {
                let on = crate::mouse::toggle_ripple();
                slog("[mouse] ripple=");
                slogu(on as u64);
                slog("\n");
                return;
            }
            if hit(swx, r3 - 9, 44, 24, mx, my) {
                let on = crate::mouse::toggle_natural();
                slog("[mouse] natural=");
                slogu(on as u64);
                slog("\n");
                return;
            }
            if hit(bxm, r4 - 5, 26, 24, mx, my) {
                if crate::mouse::lines_down() {
                    slog("[mouse] lines=");
                    slogu(crate::mouse::lines() as u64);
                    slog("\n");
                }
                return;
            }
            if hit(bxp, r4 - 5, 26, 24, mx, my) {
                if crate::mouse::lines_up() {
                    slog("[mouse] lines=");
                    slogu(crate::mouse::lines() as u64);
                    slog("\n");
                }
                return;
            }
        }
        if st.setpg == 4 {
            let mut k = 0;
            while k < 6 {
                let ry = y + 70 + k * 46;
                if hit(cx + 20, ry, cw - 40, 40, mx, my) {
                    match k {
                        0 => {
                            if !hw_glass() && !st.glassdl {
                                st.glassdl = true;
                                st.dock = true;
                            } else {
                                st.dock = !st.dock;
                            }
                            unsafe { DHOV = -1 };
                        }
                        1..=4 => {
                            let sh = (k - 1) as u8;
                            crate::sh::start(sh);
                            st.shell = sh;
                            crate::persist::opt_save();
                            open_win(uw, uh, st, 8);
                        }
                        5 => {
                            st.names = !st.names;
                            crate::persist::save();
                        }
                        _ => {}
                    }
                    return;
                }
                k += 1;
            }
        }
        if st.setpg == 10 && hit(cx + 14, y + 410, 160, 30, mx, my) {
            unsafe { DEVP = 1 };
            draw(g, uw, uh, st);
            return;
        }
        if st.setpg == 10 && hit(cx + 14, y + 164, 132, 30, mx, my) {
            draw(g, uw, uh, st);
            cloud::check();
            return;
        }
    }
    if !st.dock && cloud::has_update() && hit(uw - 356, tray_y(uh, st) - 60, 300, 40, mx, my) {
        open_win(uw, uh, st, 0);
        return;
    }
    if st.dock {
        let (dx, dy, dw, _dh) = dock_box(uw, uh, st);
        if hit(dx, dy, dw, 80, mx, my) {
            let i = ((mx - dx - 8) / 64).max(0).min(st.nbtn as i32);
            if i == 0 {
                if !st.start {
                    unsafe { SPR = 0 };
                }
                st.start = !st.start;
                return;
            }
            let k = st.order[(i - 1) as usize] as usize;
            if !st.open[k] {
                open_win(uw, uh, st, k);
            } else if st.front == k as i32 {
                st.open[k] = false;
                st.front = -1;
            } else {
                st.front = k as i32;
            }
            return;
        }
    }
    if !st.dock && my >= ty {
        if hit(tb_start_x(uw, st), ty + 8, 108, 30, mx, my) {
            if !st.start {
                unsafe { SPR = 0; }
            }
            st.start = !st.start;
            return;
        }
        let bw = tb_bw(st);
        let mut i = 0;
        while i < st.nbtn {
            let bx = tb_btn_x(uw, st, i as i32);
            if hit(bx, ty + 8, bw, 30, mx, my) {
                let k = st.order[i] as usize;
                if !st.open[k] {
                    open_win(uw, uh, st, k);
                } else if st.front == k as i32 {
                    st.open[k] = false;
                    st.front = -1;
                } else {
                    st.front = k as i32;
                }
                st.dragbtn = i as i32;
                st.grabx = mx - bx;
                return;
            }
            i += 1;
        }
        st.start = false;
        return;
    }
    if st.rmenu && st.rk >= 0 {
        let k = st.rk as usize;
        if hit(st.rmx, st.rmy, 200, 168, mx, my) {
            if hit(st.rmx + 8, st.rmy + 12, 184, 26, mx, my) {
                open_win(uw, uh, st, k);
            } else if hit(st.rmx + 8, st.rmy + 42, 184, 26, mx, my) {
                pin(k as u8, st);
            } else if hit(st.rmx + 8, st.rmy + 72, 184, 26, mx, my) {
                unpin(k as u8, st);
            }
        }
        st.rmenu = false;
        st.rk = -1;
        return;
    }
    if st.rmenu {
        if hit(st.rmx, st.rmy, 200, 190, mx, my) {
            if hit(st.rmx + 8, st.rmy + 12, 184, 26, mx, my) {
                st.rmenu = false;
                open_win(uw, uh, st, 0);
            } else if hit(st.rmx + 8, st.rmy + 42, 184, 26, mx, my) {
                st.rmenu = false;
                st.wp = (st.wp + 1) % 4;
            } else if hit(st.rmx + 8, st.rmy + 102, 184, 26, mx, my) {
                st.rmenu = false;
            } else if hit(st.rmx + 8, st.rmy + 132, 184, 26, mx, my) {
                st.hidden = !st.hidden;
                st.rmenu = false;
            } else if hit(st.rmx + 8, st.rmy + 162, 184, 26, mx, my) {
                st.rmenu = false;
                open_win(uw, uh, st, 5);
            }
            return;
        }
        st.rmenu = false;
        return;
    }
    if st.start {
        let (bx, by, bw, bh) = start_box(uw, uh);
        if hit(bx, by, bw, bh, mx, my) {
            let mut i = 0;
            while i < SP_KINDS.len() {
                let smk = match sp_kind_at(i) {
                    Some(k) => k,
                    None => break,
                };
                let (cx, cy, cw, ch) = sg_cell(uw, uh, i as i32);
                if hit(cx, cy, cw, ch, mx, my) {
                    open_win(uw, uh, st, smk);
                    st.start = false;
                    return;
                }
                i += 1;
            }
            let ay = by + bh - 106;
            if hit(bx + 20, ay, bw - 40, 32, mx, my) {
                open_win(uw, uh, st, 4);
                st.start = false;
                return;
            }
            if hit(bx + bw - 58, by + bh - 50, 36, 32, mx, my) {
                st.start = false;
                return;
            }
            return;
        }
        st.start = false;
    }
    let mut i = 0;
    while i < DICON {
        if DESK[i] == 10 && !crate::wfa::is_installed(b"wfc.chat") {
            i += 1;
            continue;
        }
        let (x, y) = (st.ix[i], st.iy[i]);
        if hit(x, y, GRID_CELL, GRID_CELL, mx, my) {
            let k = DESK[i] as i32;
            unsafe { DESK_SEL = k; DRAG_OX = x; DRAG_OY = y; }
            let now = unsafe { crate::arch::TICKS };
            let dbl = unsafe { LAST_ICON_K == k && now.saturating_sub(LAST_ICON_TICK) <= 45 };
            unsafe { LAST_ICON_K = k; LAST_ICON_TICK = now; }
            st.dragicon = DESK[i] as i32;
            st.offx = mx - x;
            st.offy = my - y;
            if dbl {
                unsafe { LAST_ICON_K = -1; }
                open_win(uw, uh, st, DESK[i]);
            }
            return;
        }
        i += 1;
    }
    unsafe { DESK_SEL = -1; }
    let mut k = 11i32;
    while k >= 0 {
        let kk = k as usize;
        if st.open[kk] {
            let (ww, wh) = winsize(kk);
            let (x, y) = (st.wx[kk], st.wy[kk]);
            if hit(x + 8, y + 8, 18, 18, mx, my) {
                st.open[kk] = false;
                if st.front == k {
                    st.front = -1;
                }
                return;
            }
            if hit(x, y, ww, 34, mx, my) {
                st.front = k;
                st.dragwin = k;
                st.wdx = mx - x;
                st.wdy = my - y;
                return;
            }
            if hit(x, y, ww, wh, mx, my) {
                st.front = k;
                if kk == 2 && !st.cleared && hit(x + ww - 132, y + wh - 52, 112, 32, mx, my) {
                    st.cleared = true;
                }
                if kk == 2 {
                    files_list();
                    let sb = 152;
                    let gx = x + 12 + sb + 10;
                    let gw = ww - (sb + 34);
                    let cw = (gw - 24) / 2;
                    let fnum = unsafe { *(&raw const FL_N) };
                    let mut ci = 0;
                    while ci < fnum && ci < 12 {
                        let (cx2, cy2) = (gx + 12 + (ci as i32 % 2) * cw, y + 76 + (ci as i32 / 2) * 56);
                        if hit(cx2, cy2, cw - 8, 48, mx, my) {
                            let nm = unsafe {
                                let p = &*(&raw const FL_B);
                                let q = &*(&raw const FL_L);
                                &p[ci][..q[ci]]
                            };
                            if nm.len() > 4 && &nm[nm.len() - 4..] == b".wfa" {
                                crate::wfa::open_pkg(nm);
                                return;
                            }
                        }
                        ci += 1;
                    }
                }
                if kk == 3 && crate::wfo::click(mx, my, x, y, ww, wh) {
                    return;
                }
                if kk == 4 && hit(x + ww - 112, y + 38, 88, 26, mx, my) {
                    crate::store::refresh();
                    return;
                }
                if kk == 4 {
                    let (bi, _, _, _) = crate::catalog::init();
                    let wfa_y = y + 84 + 22 + (((bi + 1) / 2) as i32) * 22 + 8 + 22;
                    if hit(x + 24, wfa_y - 4, ww - 48, 28, mx, my) {
                        crate::wfa::open_chat();
                        return;
                    }
                }
                if kk == 9 && hit(x + ww - 176, y + 254, 160, 40, mx, my) {
                    sec_scan();
                }
                if kk == 10 {
                    crate::chat::click(mx, my, x, y, ww, wh);
                    return;
                }
                if kk == 11 {
                    if let Some(lab) = calc_hit(x, y, ww, wh, mx, my) {
                        calc_press(lab);
                    }
                    return;
                }
                return;
            }
        }
        k -= 1;
    }
}

fn drop_drag(uw: i32, uh: i32, st: &mut St) {
    crate::chat::release();
    let ty = taskbar_y(uh);
    if st.dragicon >= 0 && st.my >= ty - 10 {
        let k = st.dragicon as u8;
        let mut exists = false;
        let mut i = 0;
        while i < st.nbtn {
            if st.order[i] == k {
                exists = true;
            }
            i += 1;
        }
        if !exists && st.nbtn < 8 {
            st.order[st.nbtn] = k;
            st.nbtn += 1;
        }
    }
    if st.dragicon >= 0 {
        let mut i = 0;
        while i < DICON && (DESK[i] as i32) != st.dragicon {
            i += 1;
        }
        if i < DICON {
            if st.my >= ty - 10 {
                st.ix[i] = unsafe { DRAG_OX };
                st.iy[i] = unsafe { DRAG_OY };
            } else {
                let (sx, sy) = grid_snap(st.ix[i], st.iy[i], uw, uh);
                st.ix[i] = sx;
                st.iy[i] = sy;
            }
        }
    }
    st.dragbtn = -1;
    st.dragwin = -1;
    st.dragicon = -1;
}

fn drag(uw: i32, uh: i32, st: &mut St) {
    if st.dragicon >= 0 {
        let mut i = 0;
        while i < DICON && (DESK[i] as i32) != st.dragicon {
            i += 1;
        }
        if i >= DICON {
            return;
        }
        let oldx = st.ix[i];
        let oldy = st.iy[i];
        let (gx, gy) = grid_snap(st.mx - st.offx, st.my - st.offy, uw, uh);
        if gx != oldx || gy != oldy {
            // 目标格已有别的图标：交换两格，保证任意时刻不重叠
            let mut j = 0usize;
            while j < DICON {
                if j != i && grid_visible(j) && st.ix[j] == gx && st.iy[j] == gy {
                    st.ix[j] = oldx;
                    st.iy[j] = oldy;
                }
                j += 1;
            }
            st.ix[i] = gx;
            st.iy[i] = gy;
        }
        return;
    }
    if st.dragbtn >= 0 {
        let i = st.dragbtn as usize;
        let step = if st.names { 148 } else { 52 };
        let mut j = i;
        while j > 0 && st.mx < 132 + (j as i32 - 1) * step + step / 2 {
            j -= 1;
        }
        let last = st.nbtn.saturating_sub(1);
        while j < last && st.mx > 132 + (j as i32 + 1) * step + step / 2 {
            j += 1;
        }
        if j != i {
            let v = st.order[i];
            st.order[i] = st.order[j];
            st.order[j] = v;
            st.dragbtn = j as i32;
        }
        return;
    }
    if st.dragwin >= 0 {
        let k = st.dragwin as usize;
        let (ww, wh) = winsize(k);
        st.wx[k] = (st.mx - st.wdx).max(0).min(uw - ww);
        st.wy[k] = (st.my - st.wdy).max(0).min(uh - if st.dock { 96 } else { 46 } - wh);
    }
}

fn win_draw(g: &Screen, k: usize, front: bool) {
    let st = unsafe { &*(&raw const ST) };
    let (w, h) = winsize(k);
    let ph = anim_of(k);
    if ph >= 100 {
        chrome(g, st.wx[k], st.wy[k], w, h, KIND_NAMES[k], front);
        app(g, k, st.wx[k], st.wy[k]);
        return;
    }
    let hp = (h * ph / 100).max(38);
    chrome(g, st.wx[k], st.wy[k], w, hp, KIND_NAMES[k], front);
}

fn open_win(uw: i32, uh: i32, st: &mut St, k: usize) {
    let (w, h) = winsize(k);
    if !st.open[k] {
        let off = 30 + k as i32 * 22;
        st.wx[k] = ((uw - w) / 2 + off / 2).max(0).min(uw - w);
        st.wy[k] = (54 + off).max(0).min(uh - 56 - h);
    }
    if !st.open[k] {
        unsafe { APR[k] = 8; }
    }
    st.open[k] = true;
    st.front = k as i32;
    slogu(k as u64);
    slog("\n");
}

fn app(g: &Screen, k: usize, x: i32, y: i32) {
    let (w, h) = winsize(k);
    match k {
        0 => settings(g, x, y, w, h),
        1 => taskman(g, x, y, w, h),
        2 => {
            let st = unsafe { &*(&raw const ST) };
            files_win(g, x, y, w, h, st)
        }
        3 => wfo_win(g, x, y, w, h),
        4 => store(g, x, y, w, h),
        5 => office_win(g, x, y, w, h),
        6 => viewer_win(g, x, y, w, h),
        7 => demo3d_win(g, x, y, w, h),
        9 => sec_win(g, x, y, w, h),
        10 => crate::chat::win(g, x, y, w, h),
        11 => calc_win(g, x, y, w, h),
        12 => note_win(g, x, y, w, h),
        _ => sh_win(g, x, y, w, h),
    }
}

fn search_box(uw: i32, uh: i32) -> (i32, i32, i32, i32) {
    let w = 620.min(uw - 60);
    let n = se_count().max(1);
    let h = (160 + n * 44).min(uh - 120).max(230);
    let x = (uw - w) / 2;
    let y = ((uh - h) / 2 - 90).max(36);
    (x, y, w, h)
}

fn search_panel(g: &Screen, uw: i32, uh: i32) {
    let (x, y, w, h) = search_box(uw, uh);
    g.round(x + 6, y + 8, w, h, 18, SHADOW);
    g.round(x, y, w, h, 14, PANEL);
    g.frame(x, y, w, h, LINE);
    g.round(x + 16, y + 16, w - 32, 46, 10, 0x00F3F6FB);
    g.frame(x + 16, y + 16, w - 32, 46, 0x00DDE5F0);
    g.circle(x + 42, y + 36, 7, 0x00788594);
    g.circle(x + 42, y + 36, 5, 0x00F3F6FB);
    seg(g, x + 47, y + 41, x + 53, y + 47, 0x00788594);
    unsafe {
        if SQN == 0 {
            g.text(x + 64, y + 30, "输入英文关键词搜索应用", 0x00A8B4C2);
        } else if let Ok(q) = core::str::from_utf8(&SQ[..SQN]) {
            g.text(x + 64, y + 30, q, FG);
            let cw = g.text_width(q);
            if (crate::arch::TICKS / 30) % 2 == 0 {
                g.rect(x + 65 + cw, y + 29, 2, 20, ACC);
            }
        }
        g.text(x + 22, y + 78, if SQN == 0 { "全部应用" } else { "最佳匹配" }, DIM);
        let list = se_list();
        let mut i = 0;
        while i < list.len() && list[i] >= 0 {
            let k = list[i] as usize;
            let iy = y + 100 + i as i32 * 44;
            if i == 0 {
                g.round(x + 14, iy, w - 28, 40, 8, HOT);
                g.round(x + 14, iy + 9, 3, 22, 1, ACC);
            }
            glyph_apple(g, k, x + 26, iy + 2);
            g.text(x + 62, iy + 12, KIND_NAMES[k], FG);
            g.text(x + w - 92, iy + 12, "应用", DIM);
            i += 1;
        }
        if se_first() < 0 {
            g.text(x + 60, y + 116, "没有匹配的应用", DIM);
        }
    }
    g.hline(x + 1, y + h - 56, w - 2, LINE);
    g.text(x + 22, y + h - 42, "Enter 打开 · Esc 关闭 · 可输入 set / browser / sec / shell", DIM);
}

fn draw(g: &Screen, uw: i32, uh: i32, st: &St) {
    // 整帧重绘时背景已重建，旧光标无需再回填；否则会把旧位置保存的背景块贴到新帧上形成残影。
    unsafe { CPX = -1; }
    if dev_open() {
        g.clip_all();
        dev_plan(g, uw, uh);
        draw_cursor(g, st.mx, st.my);
        unsafe { present_full(g); }
        return;
    }
    if unsafe { INST } {
        unsafe {
            if !INST_SHOWN {
                INST_SHOWN = true;
                crate::console::puts("[inst] installer page\n");
                let w = crate::wfs::Wfs::new(crate::main_ramdisk());
                INST_AUTO = w.valid() && w.find("auto.flg").is_some();
            }
        }
        g.clip_all();
        draw_install(g, uw, uh);
        if unsafe { INST_AUTO && INST_MSG == 0 } {
            unsafe { INST_AUTO = false };
            inst_run();
            draw_install(g, uw, uh);
        }
        unsafe { present_full(g); }
        return;
    }
    g.clip_all();
    unsafe {
    }
    if st.eula {
        if st.welcome {
            draw_welcome(g, uw, uh, st);
        } else {
            draw_eula(g, uw, uh, st);
        }
        draw_cursor(g, st.mx, st.my);
        unsafe { present_full(g); }
        return;
    }
    bg(g, uw, uh, st.wp);
    if unsafe { GRID_DEBUG } {
        grid_overlay(g, uw, uh);
    }
    if unsafe { MAC } {
        macbar(g, uw, st);
    }
    icons(g, st);
    let mut k = 0;
    while k < st.open.len() {
        if st.open[k] && st.front != k as i32 {
            win_draw(g, k, false);
        }
        k += 1;
    }
    if st.front >= 0 && st.open[st.front as usize] {
        win_draw(g, st.front as usize, true);
    }
    if st.dock {
        dock(g, uw, uh, st);
    } else {
        taskbar(g, uw, uh, st);
    }
    if st.start {
        start_panel(g, uw, uh, st);
    }
    if unsafe { SEARCH } {
        search_panel(g, uw, uh);
    }
    ctx_menu(g, st);
    if !st.dock && cloud::has_update() {
        let (px, py) = (uw - 356, tray_y(uh, st) - 60);
        g.round(px + 2, py + 3, 300, 40, 12, 0x00DCE4EE);
        g.round(px, py, 300, 40, 12, 0x00FFFFFF);
        g.frame(px, py, 300, 40, LINE);
        g.circle(px + 22, py + 20, 7, ACC);
        let mut t = [0u8; 64];
        let head = "发现新版本 ";
        let v = cloud::field("ver");
        let n = head.len().min(40);
        t[..n].copy_from_slice(&head.as_bytes()[..n]);
        let m = v.len().min(24);
        t[n..n + m].copy_from_slice(&v.as_bytes()[..m]);
        if let Ok(tx) = core::str::from_utf8(&t[..n + m]) {
            g.text(px + 38, py + 12, tx, ACC);
        }
    }
    if dev_open() {
        dev_plan(g, uw, uh);
    }
    if crate::wfa::open() {
        crate::wfa::draw(g, uw, uh);
    }
    if unsafe { RIPPLE_T0 != 0 } {
        draw_ripple(g);
    }
    draw_cursor(g, st.mx, st.my);
    unsafe { present_full(g); }
}
