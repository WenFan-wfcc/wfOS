// wfOS x64 内核 · 桌面（帧缓冲绘制，无外部依赖）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::font;

pub struct Screen {
    pub fb: *mut u32,
    pub w: i32,
    pub h: i32,
    pub pitch: i32,
}

impl Screen {
    fn px(&self, x: i32, y: i32, c: u32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        unsafe { *self.fb.add((y * self.pitch + x) as usize) = c }
    }
    fn rect(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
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
    fn frame(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.rect(x, y, w, 1, c);
        self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y, 1, h, c);
        self.rect(x + w - 1, y, 1, h, c);
    }
    fn text(&self, x: i32, y: i32, s: &str, c: u32) {
        let b = s.as_bytes();
        let mut i = 0;
        let mut cx = x;
        while i < b.len() {
            let ch = font::next_char(b, &mut i);
            let adv = font::advance(ch);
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
            cx += adv;
        }
    }
    fn text_w(&self, s: &str) -> i32 {
        font::text_width(s.as_bytes())
    }
}

const DESK_TOP: u32 = 0x0010_1B2B;
const DESK_BOT: u32 = 0x0016_2A40;
const PANEL: u32 = 0x000D_1725;
const ACC: u32 = 0x0048_C8B0;
const FG: u32 = 0x00E8_F0FF;
const DIM: u32 = 0x0090_A6BC;
const WIN: u32 = 0x001B_2433;
const BAR: u32 = 0x0022_3547;

pub unsafe fn run(fb: *mut u32, w: u32, h: u32, pitch: u32) {
    let s = Screen { fb, w: w as i32, h: h as i32, pitch: (pitch / 4) as i32 };
    let (sw, sh) = (s.w, s.h);
    let mut y = 0;
    while y < sh {
        let t = y as u32 * 255 / sh as u32;
        let c = lerp(DESK_TOP, DESK_BOT, t);
        s.rect(0, y, sw, 1, c);
        y += 1;
    }
    let mut gx = 0;
    while gx < sw {
        s.rect(gx, 0, 1, sh - 48, 0x0019_2A3D);
        gx += 64;
    }
    let mut gy = 24;
    while gy < sh - 48 {
        s.rect(0, gy, sw, 1, 0x0019_2A3D);
        gy += 64;
    }
    let panels = [("我的电脑", "WFS1 卷 · 5 个文件"), ("兼容层", "Win32 / Win64 演示"), ("关于 wfOS", "版本、著作权")];
    let mut i = 0;
    while i < 3 {
        let x = 40 + i as i32 * 150;
        s.rect(x, 64, 96, 96, 0x001E_2E42);
        s.frame(x, 64, 96, 96, ACC);
        let ic = [0x0011_2233u32, 0x0013_2A3E, 0x0010_2436][i as usize];
        s.rect(x + 24, 84, 48, 40, ic);
        s.frame(x + 24, 84, 48, 40, DIM);
        s.text(x + 8, 176, panels[i].0, FG);
        s.text(x + 8, 196, panels[i].1, DIM);
        i += 1;
    }
    s.rect(0, sh - 48, sw, 48, PANEL);
    s.rect(0, sh - 48, sw, 1, ACC);
    s.rect(12, sh - 40, 84, 32, BAR);
    s.frame(12, sh - 40, 84, 32, ACC);
    s.text(28, sh - 32, "开始", FG);
    s.rect(108, sh - 40, 120, 32, BAR);
    s.text(120, sh - 32, "演示程序", FG);
    let clock = "wfOS x64";
    let cw = s.text_w(clock);
    s.text(sw - cw - 16, sh - 32, clock, ACC);

    about(&s);
    sys(&s, sw, sh);
}

fn lerp(a: u32, b: u32, t: u32) -> u32 {
    let ch = |sh: u32| -> u32 {
        let x = (a >> sh) & 0xFF;
        let y = (b >> sh) & 0xFF;
        (x + (y - x) * t / 255) << sh
    };
    ch(16) | ch(8) | ch(0)
}

fn about(s: &Screen) {
    let x = 200;
    let y = 236;
    let w = 500;
    let h = 392;
    s.rect(x + 4, y + 4, w, h, 0x0007_0E18);
    s.rect(x, y, w, h, WIN);
    s.frame(x, y, w, h, ACC);
    s.rect(x + 1, y + 1, w - 2, 32, BAR);
    s.text(x + 12, y + 9, "关于 wfOS", FG);
    s.rect(x + w - 28, y + 9, 16, 16, 0x00C0_4A44);
    s.text(x + w - 22, y + 9, "x", FG);
    s.text(x + 20, y + 48, "wfOS x64", ACC);
    let lines = [
        "独立实现的 64 位操作系统：MBR + stage2 自举直接进入长模式",
        "自研 WFS1 文件系统与 WFX2 可执行格式，全部运行在 ring3",
        "自带 PE 兼容层：直接加载并运行真实的 Win32 / Win64 程序",
        "微内核结构：进程隔离、系统调用门、独立中断栈",
        "全程零依赖：不使用 GRUB、UEFI 固件服务或任何第三方内核",
    ];
    let mut i = 0;
    while i < lines.len() {
        s.text(x + 20, y + 84 + i as i32 * 30, lines[i], FG);
        i += 1;
    }
    s.rect(x + 20, y + 244, w - 40, 1, 0x0033_4A60);
    s.text(x + 20, y + 258, "著作权 · WenFan_wfcc    (c) 2026", DIM);
    s.text(x + 20, y + 286, "长模式 / 4GiB 恒等映射 / 1024x768x32", DIM);
    let note = "本系统采用 Rust 语言全量编写，原生支持。";
    let nw = s.text_w(note);
    s.text(x + (w - nw) / 2, y + h - 26, note, 0x0078_8CA2);
}

fn sys(s: &Screen, sw: i32, sh: i32) {
    let w = 280;
    let h = 210;
    let x = sw - w - 32;
    let y = 236;
    s.rect(x + 4, y + 4, w, h, 0x0007_0E18);
    s.rect(x, y, w, h, WIN);
    s.frame(x, y, w, h, 0x0033_4A60);
    s.rect(x + 1, y + 1, w - 2, 28, BAR);
    s.text(x + 12, y + 7, "系统信息", FG);
    let rows = [
        ("内核", "wfOS x64"),
        ("引导", "MBR 自举"),
        ("模式", "long mode"),
        ("映射", "4GiB 恒等"),
        ("显示", "1024x768x32"),
        ("用户态", "WFX2 ring3"),
        ("兼容层", "Win32 / Win64 可运行"),
    ];
    let mut i = 0;
    while i < rows.len() {
        s.text(x + 14, y + 40 + i as i32 * 24, rows[i].0, DIM);
        s.text(x + 70, y + 40 + i as i32 * 24, rows[i].1, FG);
        i += 1;
    }
}
