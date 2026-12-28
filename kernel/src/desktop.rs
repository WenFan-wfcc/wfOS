// wfOS x64 内核 · 桌面（可交互：光标 / 开始界面 / 可拖动任务栏 / 窗口 / 应用商店）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::font;
use crate::wfo;
use core::cell::Cell;

pub struct Screen {
    pub fb: *mut u32,
    pub w: i32,
    pub h: i32,
    pub pitch: i32,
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
    fn px(&self, x: i32, y: i32, c: u32) {
        if x < self.cx0.get() || y < self.cy0.get() || x >= self.cx1.get() || y >= self.cy1.get() {
            return;
        }
        let s = self.s;
        let (bx, by) = (x * s, y * s);
        unsafe {
            let mut j = 0;
            while j < s {
                let mut i = 0;
                while i < s {
                    *self.fb.add(((by + j) * self.pitch + bx + i) as usize) = c;
                    i += 1;
                }
                j += 1;
            }
        }
    }
    pub fn rect(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let mut j = 0;
        while j < h {
            let mut i = 0;
            while i < w {
                self.px(x + i, y + j, c);
                i += 1;
            }
            j += 1;
        }
    }
    pub fn frame(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.rect(x, y, w, 1, c);
        self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y, 1, h, c);
        self.rect(x + w - 1, y, 1, h, c);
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
                                self.px(cx + col, y + r as i32, c);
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
}

const DESK_TOP: u32 = 0x0013_1F30;
const DESK_BOT: u32 = 0x001A_2E45;
const PANEL: u32 = 0x000D_1725;
pub const ACC: u32 = 0x0048_C8B0;
pub const FG: u32 = 0x00E8_F0FF;
pub const DIM: u32 = 0x0090_A6BC;
const WIN: u32 = 0x001B_2433;
const BAR: u32 = 0x0022_3547;
const GOLD: u32 = 0x00D8_B060;
const RED: u32 = 0x00C0_4A44;
const LINE: u32 = 0x0033_4A60;
const HOT: u32 = 0x0027_4356;

const KIND_NAMES: [&str; 5] = ["关于 wfOS", "任务管理器", "回收站", "WFO浏览器", "应用商店"];

struct St {
    mx: i32,
    my: i32,
    left: bool,
    start: bool,
    open: [bool; 5],
    wx: [i32; 5],
    wy: [i32; 5],
    order: [u8; 4],
    dragbtn: i32,
    grabx: i32,
    ix: [i32; 6],
    iy: [i32; 6],
    dragicon: i32,
    offx: i32,
    offy: i32,
    eula: bool,
    dragwin: i32,
    wdx: i32,
    wdy: i32,
    cleared: bool,
}

static mut ST: St = St {
    mx: 320,
    my: 240,
    left: false,
    start: false,
    open: [false; 5],
    wx: [0; 5],
    wy: [0; 5],
    order: [1, 2, 3, 4],
    dragbtn: -1,
    grabx: 0,
    ix: [22, 22, 22, 22, 22, 22],
    iy: [22, 108, 194, 280, 366, 452],
    dragicon: -1,
    offx: 0,
    offy: 0,
    eula: true,
    dragwin: -1,
    wdx: 0,
    wdy: 0,
    cleared: false,
};

static mut MB: [u8; 3] = [0; 3];
static mut MI: usize = 0;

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
    outb(0x64, 0xD4);
    mwait_w();
    outb(0x60, c);
    mwait_r();
    inb(0x60);
}

fn mouse_init() {
    outb(0x64, 0xA8);
    mwait_w();
    outb(0x64, 0x20);
    mwait_r();
    let mut st = inb(0x60);
    st |= 0x02;
    st &= !0x20;
    mwait_w();
    outb(0x64, 0x60);
    mwait_w();
    outb(0x60, st);
    mcmd(0xF6);
    mcmd(0xF4);
    unsafe { MI = 0 };
}

fn mouse_poll() -> Option<(i32, i32, bool)> {
    let st = inb(0x64);
    if st & 1 == 0 {
        return None;
    }
    let d = inb(0x60);
    if st & 0x20 == 0 {
        return None;
    }
    unsafe {
        if MI == 0 && d & 0x08 == 0 {
            return None;
        }
        MB[MI] = d;
        MI += 1;
        if MI < 3 {
            return None;
        }
        MI = 0;
        let b0 = MB[0];
        let b1 = MB[1];
        let b2 = MB[2];
        if b0 & 0xC0 != 0 {
            return None;
        }
        let dx = b1 as i8 as i32;
        let dy = -(b2 as i8 as i32);
        Some((dx, dy, b0 & 0x01 != 0))
    }
}

fn lerp(a: u32, b: u32, t: u32) -> u32 {
    let ch = |sh: u32| -> u32 {
        let x = (a >> sh) & 0xFF;
        let y = (b >> sh) & 0xFF;
        (x + (y - x) * t / 255) << sh
    };
    ch(16) | ch(8) | ch(0)
}

fn chess(g: &Screen, x: i32, y: i32, w: i32, c: u32) {
    let u = (w / 8).max(2);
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

fn title(g: &Screen, x: i32, y: i32, w: i32, t: &str) {
    g.rect(x + 1, y + 1, w - 2, 24, BAR);
    g.text(x + 10, y + 5, t, FG);
    g.rect(x + w - 22, y + 4, 14, 14, RED);
    g.text(x + w - 19, y + 3, "x", FG);
}

fn winsize(k: usize) -> (i32, i32) {
    match k {
        0 => (560, 236),
        1 => (520, 240),
        2 => (420, 210),
        3 => (520, 300),
        _ => (520, 300),
    }
}

fn hit(x: i32, y: i32, w: i32, h: i32, mx: i32, my: i32) -> bool {
    mx >= x && my >= y && mx < x + w && my < y + h
}

fn taskbar_y(uh: i32) -> i32 {
    uh - 44
}

fn btn_x(i: i32) -> i32 {
    118 + i * 128
}

fn draw_desktop(g: &Screen, uw: i32, uh: i32) {
    let mut y = 0;
    while y < uh {
        let t = y as u32 * 255 / uh as u32;
        g.rect(0, y, uw, 1, lerp(DESK_TOP, DESK_BOT, t));
        y += 1;
    }
    let mut gx = 0;
    while gx < uw {
        g.rect(gx, 0, 1, uh - 44, 0x0016_2534);
        gx += 80;
    }
    let mut gy = 20;
    while gy < uh - 44 {
        g.rect(0, gy, uw, 1, 0x0016_2534);
        gy += 80;
    }
}

fn glyph(g: &Screen, i: usize, x: i32, y: i32) {
    if i == 1 {
        chess(g, x + 26, y + 10, 32, GOLD);
    } else if i == 4 {
        g.rect(x + 16, y + 10, 52, 40, 0x0011_2637);
        g.frame(x + 16, y + 10, 52, 40, ACC);
        g.rect(x + 18, y + 12, 48, 36, 0x0016_3248);
        g.rect(x + 39, y + 12, 3, 36, ACC);
        g.rect(x + 24, y + 12, 2, 36, 0x0036_6E86);
        g.rect(x + 56, y + 12, 2, 36, 0x0036_6E86);
        g.rect(x + 18, y + 28, 48, 3, ACC);
    } else if i == 5 {
        g.rect(x + 22, y + 12, 40, 36, 0x0012_2A3E);
        g.frame(x + 22, y + 12, 40, 36, GOLD);
        g.rect(x + 28, y + 20, 28, 2, GOLD);
        g.rect(x + 28, y + 27, 20, 2, GOLD);
        g.rect(x + 28, y + 34, 24, 2, GOLD);
    } else if i == 0 {
        g.rect(x + 16, y + 10, 52, 34, 0x0012_2A3E);
        g.frame(x + 16, y + 10, 52, 34, ACC);
        g.rect(x + 20, y + 14, 44, 26, 0x0016_3248);
        g.rect(x + 38, y + 44, 8, 6, DIM);
        g.rect(x + 28, y + 50, 28, 3, DIM);
    } else if i == 2 {
        g.rect(x + 20, y + 10, 44, 36, 0x0012_2A3E);
        g.frame(x + 20, y + 10, 44, 36, ACC);
        g.rect(x + 26, y + 18, 32, 3, ACC);
        g.rect(x + 30, y + 26, 24, 3, DIM);
        g.rect(x + 26, y + 34, 32, 3, ACC);
    } else if i == 6 {
        g.rect(x + 34, y + 10, 16, 6, GOLD);
        g.rect(x + 34, y + 50, 16, 6, GOLD);
        g.rect(x + 16, y + 26, 6, 16, GOLD);
        g.rect(x + 62, y + 26, 6, 16, GOLD);
        g.rect(x + 25, y + 17, 34, 32, 0x0012_2A3E);
        g.frame(x + 25, y + 17, 34, 32, GOLD);
        g.rect(x + 36, y + 28, 12, 10, 0x000D_1725);
        g.frame(x + 36, y + 28, 12, 10, GOLD);
    } else {
        g.rect(x + 24, y + 14, 36, 6, DIM);
        g.rect(x + 20, y + 20, 44, 30, 0x0012_2A3E);
        g.frame(x + 20, y + 20, 44, 30, DIM);
        g.rect(x + 28, y + 28, 4, 16, LINE);
        g.rect(x + 38, y + 28, 4, 16, LINE);
        g.rect(x + 48, y + 28, 4, 16, LINE);
    }
}

fn draw_icons(g: &Screen, st: &St) {
    let names = ["我的电脑", "开始界面", "任务管理器", "回收站", "WFO浏览器", "应用商店"];
    let mut i = 0;
    while i < 6 {
        let x = st.ix[i as usize];
        let y = st.iy[i as usize];
        let hov = hit(x, y, 84, 74, st.mx, st.my);
        if hov {
            g.rect(x, y, 84, 74, HOT);
            g.frame(x, y, 84, 74, ACC);
        }
        glyph(g, i, x, y);
        let nw = g.text_width(names[i]);
        g.text(x + (84 - nw) / 2, y + 52, names[i], FG);
        i += 1;
    }
}

fn draw_app(g: &Screen, k: usize, x: i32, y: i32) {
    let (w, h) = winsize(k);
    match k {
        0 => about(g, x, y, w, h),
        1 => taskman(g, x, y, w, h),
        2 => recycle(g, x, y, w, h),
        3 => wfo::window(g, x, y, w, h),
        _ => store(g, x, y, w, h),
    }
}

fn about(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.rect(x + 5, y + 5, w, h, 0x0007_0E18);
    g.rect(x, y, w, h, WIN);
    g.frame(x, y, w, h, ACC);
    title(g, x, y, w, "关于 wfOS");
    g.text(x + 14, y + 32, "wfOS x64", ACC);
    let lines = [
        "独立实现的 64 位操作系统：MBR + stage2 自举直接进入长模式",
        "自研 WFS1 文件系统与 WFX2 可执行格式，全部运行在 ring3",
        "自带 PE 兼容层：直接加载并运行真实的 Win32 / Win64 程序",
        "显示自适应：720p 到 4K 全部主流分辨率，界面自动缩放",
        "微内核结构：进程隔离、系统调用门、独立中断栈",
    ];
    let mut i = 0;
    while i < lines.len() {
        g.text(x + 14, y + 60 + i as i32 * 24, lines[i], FG);
        i += 1;
    }
    g.rect(x + 14, y + h - 52, w - 28, 1, LINE);
    g.text(x + 14, y + h - 42, "著作权 WenFan_wfcc   (c) 2026", DIM);
    let note = "本系统采用 Rust 语言全量编写，原生支持。";
    let nw = g.text_width(note);
    g.text(x + (w - nw) / 2, y + h - 20, note, 0x0078_8CA2);
}

fn taskman(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.rect(x + 5, y + 5, w, h, 0x0007_0E18);
    g.rect(x, y, w, h, WIN);
    g.frame(x, y, w, h, LINE);
    title(g, x, y, w, "任务管理器");
    g.text(x + 12, y + 30, "进程", DIM);
    let rows = [
        ("wfOS 内核", "ring0"),
        ("hello", "ring3"),
        ("pehost", "ring3"),
        ("桌面与窗口", "ring0"),
        ("WFO 浏览器内核", "ring0"),
    ];
    let mut i = 0;
    while i < rows.len() {
        g.text(x + 12, y + 48 + i as i32 * 20, rows[i].0, FG);
        g.text(x + w - 76, y + 48 + i as i32 * 20, rows[i].1, DIM);
        i += 1;
    }
    g.rect(x + 12, y + 150, w - 24, 1, LINE);
    g.text(x + 12, y + 158, "内核", DIM);
    g.text(x + 96, y + 158, "长模式 · 微内核 · ring0", FG);
    g.text(x + 12, y + 178, "显示", DIM);
    num(g, x + 96, y + 178, (g.w / g.s) as u64, FG);
    g.text(x + 152, y + 178, "x", DIM);
    num(g, x + 162, y + 178, (g.h / g.s) as u64, FG);
    g.text(x + 12, y + 198, "网络", DIM);
    g.text(x + 96, y + 198, crate::net::status(), FG);
}

fn recycle(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    let st = unsafe { &*(&raw const ST) };
    g.rect(x + 5, y + 5, w, h, 0x0007_0E18);
    g.rect(x, y, w, h, WIN);
    g.frame(x, y, w, h, LINE);
    title(g, x, y, w, "回收站");
    if st.cleared {
        g.text(x + 12, y + 60, "回收站是空的", DIM);
        g.text(x + 12, y + 82, "删除的文件会先放到这里", DIM);
        return;
    }
    let rows = [("桌面笔记.txt", "2.4 KB"), ("旧配置.cfg", "1.1 KB"), ("截图.png", "18 KB")];
    let mut i = 0;
    while i < rows.len() {
        g.rect(x + 12, y + 36 + i as i32 * 28, 12, 12, LINE);
        g.text(x + 32, y + 34 + i as i32 * 28, rows[i].0, FG);
        g.text(x + w - 64, y + 34 + i as i32 * 28, rows[i].1, DIM);
        i += 1;
    }
    g.text(x + 12, y + h - 56, "3 项 · 21.5 KB", DIM);
    let bx = x + 12;
    let by = y + h - 34;
    let hov = hit(bx, by, 96, 22, st.mx, st.my);
    g.rect(bx, by, 96, 22, if hov { HOT } else { BAR });
    g.frame(bx, by, 96, 22, ACC);
    g.text(bx + 10, by + 6, "清空回收站", FG);
}

fn store(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.rect(x + 5, y + 5, w, h, 0x0007_0E18);
    g.rect(x, y, w, h, WIN);
    g.frame(x, y, w, h, GOLD);
    title(g, x, y, w, "应用商店");
    g.text(x + 14, y + 30, "wfOS 应用商店", GOLD);
    g.text(x + 14, y + 50, "把打包好的应用放进 WFS 根目录，这里就会显示", DIM);
    g.rect(x + 14, y + 70, w - 28, 1, LINE);
    let (names, n) = app_list();
    let mut i = 0;
    while i < n {
        let iy = y + 78 + i as i32 * 30;
        g.rect(x + 14, iy, 26, 22, 0x0012_2A3E);
        g.frame(x + 14, iy, 26, 22, ACC);
        g.text(x + 17, iy + 3, "wf", ACC);
        g.text(x + 50, iy + 3, names[i], FG);
        g.text(x + w - 62, iy + 3, "可运行", DIM);
        i += 1;
    }
    if n == 0 {
        g.text(x + 14, y + 82, "还没有上架的应用", DIM);
    }
    g.text(x + 14, y + h - 40, "安装包格式：WFX2（.wfx） · 兼容层程序：.exe", DIM);
    g.text(x + 14, y + h - 22, "上传入口：把文件拷进磁盘镜像的 WFS1 卷即可", DIM);
}

static mut APP_NAMES: [[u8; 24]; 8] = [[0; 24]; 8];
static mut APP_LENS: [usize; 8] = [0; 8];
static mut APP_N: usize = 0;
static mut APP_INIT: bool = false;

fn app_list() -> ([&'static str; 8], usize) {
    unsafe {
        if !APP_INIT {
            APP_INIT = true;
            APP_N = 0;
            let w = crate::wfs::Wfs::new(0x80000);
            if w.valid() {
                w.list(|_ino, nm| {
                    let n = nm.len().min(23);
                    let k = APP_N;
                    let ok = nm.ends_with(b".wfx") || nm.ends_with(b".exe");
                    if k < 8 && n > 4 && ok {
                        APP_NAMES[k][..n].copy_from_slice(&nm[..n]);
                        APP_LENS[k] = n;
                        APP_N += 1;
                    }
                });
            }
        }
        let mut out: [&'static str; 8] = [""; 8];
        let mut i = 0;
        while i < APP_N {
            out[i] = core::str::from_utf8(&APP_NAMES[i][..APP_LENS[i]]).unwrap_or("?");
            i += 1;
        }
        (out, APP_N)
    }
}

fn draw_eula(g: &Screen, uw: i32, uh: i32, st: &St) {
    g.rect(0, 0, uw, uh, 0x000A_1219);
    let w = 720.min(uw - 60).max(320);
    let h = 400.min(uh - 40).max(220);
    let x = (uw - w) / 2;
    let y = (uh - h) / 2 - 10;
    g.rect(x + 6, y + 6, w, h, 0x0004_080C);
    g.rect(x, y, w, h, 0x0015_2233);
    g.frame(x, y, w, h, GOLD);
    g.rect(x + 1, y + 1, w - 2, 28, BAR);
    g.text(x + 14, y + 7, "wfOS 用户协议", FG);
    let lines = [
        "一、本系统当前为非正式版，属于开发预览阶段，可能存在隐性缺陷。",
        "二、正式版发布后，本协议将同步修订，届时以最新版本为准。",
        "三、请在使用前自行备份重要数据，非正式版不对数据安全作承诺。",
        "四、本系统可自由安装、复制与分发，请保留著作权标识与协议原文。",
        "五、本系统的全部知识产权归 WenFan_wfcc 所有，协议解释权归作者。",
    ];
    let mut i = 0;
    while i < lines.len() {
        g.text(x + 20, y + 52 + i as i32 * 26, lines[i], FG);
        i += 1;
    }
    g.rect(x + 20, y + 190, w - 40, 1, LINE);
    g.text(x + 20, y + 200, "本协议版本：v1（首版） · 著作权 WenFan_wfcc", DIM);
    g.text(x + 20, y + 222, "版本历史：github.com/WenFan-wfcc/wfOS-EULA", DIM);
    let bw = 200;
    let bx = (uw - bw) / 2;
    let by = y + h - 62;
    let hov = hit(bx, by, bw, 34, st.mx, st.my);
    g.rect(bx, by, bw, 34, if hov { ACC } else { BAR });
    g.frame(bx, by, bw, 34, ACC);
    let t = "同意并继续";
    let tw = g.text_width(t);
    g.text(bx + (bw - tw) / 2, by + 10, t, FG);
}

fn draw_taskbar(g: &Screen, uw: i32, uh: i32, st: &St) {
    let ty = taskbar_y(uh);
    g.rect(0, ty, uw, 44, PANEL);
    g.rect(0, ty, uw, 1, ACC);
    let sh = hit(8, ty + 6, 96, 32, st.mx, st.my) || st.start;
    g.rect(8, ty + 6, 96, 32, if sh { HOT } else { BAR });
    g.frame(8, ty + 6, 96, 32, GOLD);
    chess(g, 16, ty + 12, 18, GOLD);
    g.text(38, ty + 14, "开始", FG);
    let mut i = 0;
    while i < 4 {
        let k = st.order[i] as usize;
        let bx = btn_x(i as i32);
        let active = st.open[k];
        let hov = hit(bx, ty + 6, 120, 32, st.mx, st.my);
        g.rect(bx, ty + 6, 120, 32, if active { 0x001A_3348 } else if hov { HOT } else { BAR });
        g.frame(bx, ty + 6, 120, 32, if active { ACC } else { LINE });
        g.text(bx + 10, ty + 14, KIND_NAMES[k], FG);
        i += 1;
    }
    let cw = g.text_width("wfOS x64");
    g.text(uw - cw - 12, ty + 14, "wfOS x64", ACC);
}

fn tile_pos(i: i32, uw: i32) -> (i32, i32, i32, i32) {
    let tw = 210;
    let th = 140;
    let gap = 30;
    let x0 = (uw - (4 * tw + 3 * gap)) / 2;
    let col = i % 4;
    let row = i / 4;
    (x0 + col * (tw + gap), 168 + row * (th + gap), tw, th)
}

fn draw_start_page(g: &Screen, uw: i32, uh: i32, st: &St) {
    g.rect(0, 0, uw, uh, 0x000A_1219);
    let mut y = 0;
    while y < uh {
        let t = y as u32 * 255 / uh as u32;
        g.rect(0, y, uw, 1, lerp(0x0010_1B26, 0x0018_2A38, t));
        y += 1;
    }
    chess(g, 48, 40, 30, GOLD);
    g.text(92, 44, "wfOS 开始界面", FG);
    g.text(92, 64, "全部应用", DIM);
    let items = ["我的电脑", "任务管理器", "回收站", "WFO浏览器", "应用商店", "设置", "关于 wfOS"];
    let caps = ["系统信息", "进程与运行", "已删除的文件", "自研内核", "应用上架", "偏好设定", "版本与协议"];
    let mut i = 0;
    while i < 7 {
        let (x, y, tw, th) = tile_pos(i as i32, uw);
        let hov = hit(x, y, tw, th, st.mx, st.my);
        g.rect(x + 4, y + 4, tw, th, 0x0006_0C12);
        g.rect(x, y, tw, th, if hov { 0x001C_3346 } else { 0x0014_2434 });
        g.frame(x, y, tw, th, if hov { ACC } else { LINE });
        let gids = [0, 2, 3, 4, 5, 6, 0];
        glyph(g, gids[i as usize], x + (tw - 84) / 2, y + 26);
        let nw = g.text_width(items[i]);
        g.text(x + (tw - nw) / 2, y + 96, items[i], FG);
        let cw = g.text_width(caps[i]);
        g.text(x + (tw - cw) / 2, y + 116, caps[i], DIM);
        i += 1;
    }
    let hint = "点击空白处返回桌面　·　点任意应用直接打开";
    let hw = g.text_width(hint);
    g.text((uw - hw) / 2, uh - 92, hint, DIM);
}

fn draw_cursor(g: &Screen, mx: i32, my: i32) {
    g.rect(mx, my, 1, 14, 0x00FF_FFFF);
    let mut i = 0;
    while i < 10 {
        g.rect(mx, my + i, 1 + i / 3, 1, 0x00FF_FFFF);
        i += 1;
    }
    g.rect(mx + 1, my + 11, 5, 1, 0x00FF_FFFF);
    g.rect(mx + 1, my + 12, 3, 1, 0x00FF_FFFF);
    g.rect(mx + 1, my, 1, 10, 0x0014_202E);
}

pub unsafe fn run(fb: *mut u32, w: u32, h: u32, pitch: u32) -> ! {
    let mut s = w as i32 / 1280;
    if s < 1 {
        s = 1;
    }
    let g = Screen {
        fb,
        w: w as i32,
        h: h as i32,
        pitch: (pitch / 4) as i32,
        s,
        cx0: Cell::new(0),
        cy0: Cell::new(0),
        cx1: Cell::new(0),
        cy1: Cell::new(0),
    };
    let (uw, uh) = (g.w / s, g.h / s);
    mouse_init();

    let st = &mut *(&raw mut ST);
    st.open = [false; 5];
    st.order = [1, 2, 3, 4];
    st.start = false;
    st.eula = true;
    st.mx = uw / 3;
    st.my = uh / 2;

    draw(&g, uw, uh, st);
    loop {
        let mut moved = false;
        while let Some((dx, dy, l)) = mouse_poll() {
            let nx = (st.mx + dx).max(0).min(uw - 1);
            let ny = (st.my + dy).max(0).min(uh - 1);
            st.mx = nx;
            st.my = ny;
            let mut redraw = dx != 0 || dy != 0;
            if l && !st.left {
                click(&g, uw, uh, st);
                redraw = true;
            } else if !l && st.left {
                st.dragbtn = -1;
                st.dragwin = -1;
                st.dragicon = -1;
                redraw = true;
            } else if l && st.left {
                drag(uw, uh, st);
                redraw = true;
            }
            st.left = l;
            moved = moved || redraw;
        }
        if moved {
            draw(&g, uw, uh, st);
        }
    }
}

fn click(g: &Screen, uw: i32, uh: i32, st: &mut St) {
    let ty = taskbar_y(uh);
    let (mx, my) = (st.mx, st.my);
    if st.eula {
        let bw = 200;
        let bx = (uw - bw) / 2;
        let eh = 400.min(uh - 40).max(220);
        let by = (uh - eh) / 2 - 10 + eh - 62;
        if hit(bx, by, bw, 34, mx, my) {
            st.eula = false;
        }
        return;
    }
    if my >= ty {
        if hit(8, ty + 6, 96, 32, mx, my) {
            st.start = !st.start;
            return;
        }
        let mut i = 0;
        while i < 4 {
            let bx = btn_x(i as i32);
            if hit(bx, ty + 6, 120, 32, mx, my) {
                let k = st.order[i] as usize;
                if st.open[k] {
                    st.open[k] = false;
                } else {
                    open_win(uw, uh, st, k);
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
    if st.start {
        let kinds: [i32; 7] = [0, 1, 2, 3, 4, -1, 0];
        let mut i = 0;
        while i < 7 {
            let (x, y, tw, th) = tile_pos(i as i32, uw);
            if hit(x, y, tw, th, mx, my) {
                if kinds[i] >= 0 {
                    open_win(uw, uh, st, kinds[i] as usize);
                }
                st.start = false;
                return;
            }
            i += 1;
        }
        st.start = false;
        return;
    }
    let mut i = 0;
    while i < 6 {
        let x = st.ix[i as usize];
        let y = st.iy[i as usize];
        if hit(x, y, 84, 74, mx, my) {
            st.dragicon = i;
            st.offx = mx - x;
            st.offy = my - y;
            match i {
                0 => open_win(uw, uh, st, 0),
                1 => st.start = true,
                2 => open_win(uw, uh, st, 1),
                3 => open_win(uw, uh, st, 2),
                4 => open_win(uw, uh, st, 3),
                _ => open_win(uw, uh, st, 4),
            }
            return;
        }
        i += 1;
    }
    let mut k = 4i32;
    while k >= 0 {
        let kk = k as usize;
        if st.open[kk] {
            let (ww, wh) = winsize(kk);
            let (x, y) = (st.wx[kk], st.wy[kk]);
            if hit(x + ww - 24, y + 4, 18, 18, mx, my) {
                st.open[kk] = false;
                return;
            }
            if hit(x, y, ww, 24, mx, my) {
                st.dragwin = k;
                st.wdx = mx - x;
                st.wdy = my - y;
                return;
            }
            if kk == 2 && !st.cleared && hit(x + 12, y + wh - 34, 96, 22, mx, my) {
                st.cleared = true;
                return;
            }
            if hit(x, y, ww, wh, mx, my) {
                return;
            }
        }
        k -= 1;
    }
    let _ = g;
}

fn drag(uw: i32, uh: i32, st: &mut St) {
    if st.dragicon >= 0 {
        let i = st.dragicon as usize;
        st.ix[i] = (st.mx - st.offx).max(0).min(uw - 88);
        st.iy[i] = (st.my - st.offy).max(0).min(uh - 44 - 78);
        return;
    }
    if st.dragbtn >= 0 {
        let i = st.dragbtn as usize;
        let mut j = i;
        while j > 0 && st.mx < btn_x(j as i32 - 1) + 60 {
            j -= 1;
        }
        while j < 3 && st.mx > btn_x(j as i32 + 1) + 60 {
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
        let nx = (st.mx - st.wdx).max(0).min(uw - ww);
        let ny = (st.my - st.wdy).max(0).min(uh - 44 - wh);
        st.wx[k] = nx;
        st.wy[k] = ny;
    }
}

fn open_win(uw: i32, uh: i32, st: &mut St, k: usize) {
    let (w, h) = winsize(k);
    if !st.open[k] {
        let off = 40 + (k as i32) * 26;
        st.wx[k] = (uw - w) / 2 + off / 2;
        st.wy[k] = 60 + off;
        if st.wy[k] + h > uh - 50 {
            st.wy[k] = uh - 50 - h;
        }
    }
    st.open[k] = true;
}

fn draw(g: &Screen, uw: i32, uh: i32, st: &St) {
    g.clip_all();
    if st.eula {
        draw_eula(g, uw, uh, st);
        draw_cursor(g, st.mx, st.my);
        return;
    }
    draw_desktop(g, uw, uh);
    draw_icons(g, st);
    draw_taskbar(g, uw, uh, st);
    let mut k = 0;
    while k < 5 {
        if st.open[k] {
            draw_app(g, k, st.wx[k], st.wy[k]);
        }
        k += 1;
    }
    if st.start {
        draw_start_page(g, uw, uh, st);
        draw_cursor(g, st.mx, st.my);
        return;
    }
    draw_cursor(g, st.mx, st.my);
}
