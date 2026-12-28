// wfOS x64 内核 · 桌面与窗口（分辨率自适应：720p 至 4K）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::arch;
use crate::font;
use crate::wfo;

pub struct Screen {
    pub fb: *mut u32,
    pub w: i32,
    pub h: i32,
    pub pitch: i32,
    pub s: i32,
}

impl Screen {
    fn px(&self, x: i32, y: i32, c: u32) {
        let s = self.s;
        let (bx, by) = (x * s, y * s);
        if bx < 0 || by < 0 || bx + s > self.w || by + s > self.h {
            return;
        }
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

const DESK_TOP: u32 = 0x0010_1B2B;
const DESK_BOT: u32 = 0x0016_2A40;
const PANEL: u32 = 0x000D_1725;
pub const ACC: u32 = 0x0048_C8B0;
pub const FG: u32 = 0x00E8_F0FF;
pub const DIM: u32 = 0x0090_A6BC;
const WIN: u32 = 0x001B_2433;
const BAR: u32 = 0x0022_3547;
const GOLD: u32 = 0x00D8_B060;
const RED: u32 = 0x00C0_4A44;
const LINE: u32 = 0x0033_4A60;

pub unsafe fn run(fb: *mut u32, w: u32, h: u32, pitch: u32) -> ! {
    let mut s = w as i32 / 1280;
    if s < 1 {
        s = 1;
    }
    let g = Screen { fb, w: w as i32, h: h as i32, pitch: (pitch / 4) as i32, s };
    let (uw, uh) = (g.w / s, g.h / s);
    let mut y = 0;
    while y < uh {
        let t = y as u32 * 255 / uh as u32;
        g.rect(0, y, uw, 1, lerp(DESK_TOP, DESK_BOT, t));
        y += 1;
    }
    let mut gx = 0;
    while gx < uw {
        g.rect(gx, 0, 1, uh - 48, 0x0019_2A3D);
        gx += 64;
    }
    let mut gy = 24;
    while gy < uh - 48 {
        g.rect(0, gy, uw, 1, 0x0019_2A3D);
        gy += 64;
    }

    let icons = [
        ("我的电脑", "WFS1 卷"),
        ("开始界面", "全部命令"),
        ("任务管理器", "进程与性能"),
        ("回收站", "已删除项"),
    ];
    let mut i = 0;
    while i < 4 {
        let x = 40 + i as i32 * 132;
        g.rect(x, 22, 92, 80, 0x001E_2E42);
        g.frame(x, 22, 92, 80, ACC);
        if i == 1 {
            chess(&g, x + 30, 30, 32, GOLD);
        } else {
            g.rect(x + 22, 38, 46, 32, 0x0011_2233);
            g.frame(x + 22, 38, 46, 32, DIM);
        }
        g.text(x, 106, icons[i].0, FG);
        g.text(x, 124, icons[i].1, DIM);
        i += 1;
    }

    about(&g, 40, 140, 600, 236);
    taskman(&g, 660, 140, 580, 236);
    recycle(&g, 330, 392, 420, 200);
    wfo::window(&g, 770, 392, 470, 328);

    taskbar(&g, uw, uh);
    start(&g, uh);
    halt()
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
    let u = w / 8;
    g.rect(x + 3 * u, y, 2 * u, u, c);
    g.rect(x + 2 * u, y + u, 4 * u, u, c);
    g.rect(x + 3 * u, y + 2 * u, 2 * u, u, c);
    g.rect(x + 2 * u, y + 3 * u, 4 * u, u, c);
    g.rect(x + 3 * u, y + 4 * u, 2 * u, 3 * u, c);
    g.rect(x + u, y + 7 * u, 6 * u, u, c);
    g.rect(x, y + 8 * u - u / 2, 8 * u, u / 2, c);
}

fn title(g: &Screen, x: i32, y: i32, w: i32, t: &str) {
    g.rect(x + 1, y + 1, w - 2, 24, BAR);
    g.text(x + 10, y + 5, t, FG);
    g.rect(x + w - 22, y + 4, 14, 14, RED);
    g.text(x + w - 19, y + 3, "x", FG);
}

fn about(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.rect(x + 4, y + 4, w, h, 0x0007_0E18);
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
    g.rect(x + 4, y + 4, w, h, 0x0007_0E18);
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
    num(g, x + 96, y + 178, g.w as u64);
    g.text(x + 156, y + 178, "x", DIM);
    num(g, x + 166, y + 178, g.h as u64);
    g.text(x + 12, y + 198, "网络", DIM);
    g.text(x + 96, y + 198, crate::net::status(), FG);
}

fn num(g: &Screen, x: i32, y: i32, mut v: u64) {
    if v == 0 {
        g.text(x, y, "0", FG);
        return;
    }
    let mut d = [0u8; 12];
    let mut k = 12;
    while v > 0 {
        k -= 1;
        d[k] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    g.text(x, y, core::str::from_utf8(&d[k..]).unwrap_or("?"), FG);
}

fn recycle(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.rect(x + 4, y + 4, w, h, 0x0007_0E18);
    g.rect(x, y, w, h, WIN);
    g.frame(x, y, w, h, LINE);
    title(g, x, y, w, "回收站");
    let rows = [("桌面笔记.txt", "2.4 KB"), ("旧配置.cfg", "1.1 KB"), ("截图.png", "18 KB")];
    let mut i = 0;
    while i < rows.len() {
        g.rect(x + 12, y + 36 + i as i32 * 28, 12, 12, LINE);
        g.text(x + 32, y + 34 + i as i32 * 28, rows[i].0, FG);
        g.text(x + w - 64, y + 34 + i as i32 * 28, rows[i].1, DIM);
        i += 1;
    }
    g.text(x + 12, y + h - 56, "3 项 · 21.5 KB", DIM);
    g.rect(x + 12, y + h - 34, 96, 22, BAR);
    g.frame(x + 12, y + h - 34, 96, 22, ACC);
    g.text(x + 22, y + h - 28, "清空回收站", FG);
}

fn taskbar(g: &Screen, uw: i32, uh: i32) {
    g.rect(0, uh - 48, uw, 48, PANEL);
    g.rect(0, uh - 48, uw, 1, ACC);
    g.rect(10, uh - 40, 96, 32, BAR);
    g.frame(10, uh - 40, 96, 32, ACC);
    chess(g, 16, uh - 40, 16, GOLD);
    g.text(34, uh - 32, "开始", FG);
    let quick = ["任务管理器", "回收站", "WFO 浏览器"];
    let mut i = 0;
    while i < 3 {
        let x = 112 + i as i32 * 116;
        g.rect(x, uh - 40, 108, 32, BAR);
        g.text(x + 8, uh - 32, quick[i], FG);
        i += 1;
    }
    let cw = g.text_width("wfOS x64");
    g.text(uw - cw - 12, uh - 32, "wfOS x64", ACC);
}

fn start(g: &Screen, uh: i32) {
    let (w, h) = (300, 296);
    let (x, y) = (10, uh - 48 - h);
    g.rect(x + 4, y + 4, w, h, 0x0007_0E18);
    g.rect(x, y, w, h, 0x0012_1E2E);
    g.frame(x, y, w, h, GOLD);
    g.rect(x + 1, y + 1, w - 2, 38, 0x001B_2A3C);
    chess(g, x + 8, y + 6, 28, GOLD);
    g.text(x + 46, y + 8, "开始界面", FG);
    g.text(x + 46, y + 26, "快捷命令 · WenFan_wfcc", DIM);
    let items = [
        "我的电脑",
        "任务管理器",
        "回收站",
        "WFO 浏览器",
        "命令提示符",
        "运行",
        "控制面板",
        "设置",
        "关于 wfOS",
    ];
    let mut i = 0;
    while i < items.len() {
        let iy = y + 46 + i as i32 * 24;
        g.rect(x + 8, iy, w - 16, 22, if i == 3 { 0x001B_3348 } else { 0x0012_1E2E });
        g.rect(x + 14, iy + 4, 4, 14, if i == 3 { ACC } else { LINE });
        g.text(x + 26, iy + 3, items[i], FG);
        i += 1;
    }
    g.text(x + 12, y + h - 22, "Ctrl+Alt+Del 直接打开任务管理器", DIM);
}

fn halt() -> ! {
    loop {
        unsafe { core::arch::asm!("cli", "hlt") }
    }
}
