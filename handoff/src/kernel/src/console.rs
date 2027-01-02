// wfOS x64 内核 · 文本控制台（帧缓冲 + 串口镜像，16x16 字形）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::arch;
use crate::font::GLYPHS;

pub const BG: u32 = 0x0010_1C_2C;
pub const FG: u32 = 0x00E8_F0FF;
pub const ACC: u32 = 0x0048_C8B0;
pub const CW: u32 = 16;
pub const CH: u32 = 16;

pub static mut BPP: u32 = 32;

pub fn set_bpp(b: u32) {
    unsafe {
        BPP = if b == 24 || b == 16 { b } else { 32 };
    }
}

fn rgb565(c: u32) -> u16 {
    (((c >> 8) & 0xF800) | ((c >> 5) & 0x07E0) | ((c >> 3) & 0x001F)) as u16
}

unsafe fn putpx(idx: usize, c: u32) {
    let b = BPP;
    let fb = CON.fb;
    if b == 32 {
        *fb.add(idx / 4) = c;
    } else if b == 24 {
        let p = fb as *mut u8;
        *p.add(idx) = c as u8;
        *p.add(idx + 1) = (c >> 8) as u8;
        *p.add(idx + 2) = (c >> 16) as u8;
    } else {
        *(fb as *mut u16).add(idx / 2) = rgb565(c);
    }
}

pub struct Console {
    pub fb: *mut u32,
    pub pitch: u32,
    pub w: u32,
    pub h: u32,
    pub cols: u32,
    pub rows: u32,
    pub x: u32,
    pub y: u32,
    pub color: u32,
}

pub static mut CON: Console = Console {
    fb: core::ptr::null_mut(),
    pitch: 0,
    w: 0,
    h: 0,
    cols: 0,
    rows: 0,
    x: 0,
    y: 0,
    color: FG,
};

pub fn wipe(color: u32) {
    unsafe {
        let c = &*core::ptr::addr_of!(CON);
        if c.fb.is_null() || c.pitch == 0 {
            return;
        }
        let mut y = 0u32;
        while y < c.h {
            let row = (y * c.pitch) as usize;
            let pb = (BPP / 8) as usize;
            let mut x = 0u32;
            while x < c.w {
                putpx(row + x as usize * pb, color);
                x += 1;
            }
            y += 1;
        }
        CON.x = 0;
        CON.y = 0;
    }
}

fn glyph(c: u32) -> Option<&'static [u16; 16]> {
    let t = &GLYPHS;
    let (mut lo, mut hi) = (0usize, t.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        let (code, g) = &t[mid];
        if *code == c {
            return Some(g);
        } else if *code < c {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

pub fn init(fb: *mut u32, w: u32, h: u32, pitch: u32) {
    unsafe {
        let c = &mut *(&raw mut CON);
        c.fb = fb;
        c.pitch = pitch;
        c.w = w;
        c.h = h;
        c.cols = w / CW;
        c.rows = h / CH;
        c.x = 0;
        c.y = 0;
        c.color = FG;
    }
    clear();
}

pub fn fill(x: u32, y: u32, w: u32, h: u32, color: u32) {
    unsafe {
        let c = &*(&raw const CON);
        if c.fb.is_null() {
            return;
        }
        for yy in y..(y + h).min(c.h) {
            for xx in x..(x + w).min(c.w) {
                putpx((yy * c.pitch) as usize + xx as usize * (BPP / 8) as usize, color);
            }
        }
    }
}


pub fn clear() {
    unsafe {
        let c = &*(&raw const CON);
        fill(0, 0, c.w, c.h, BG);
        let m = &mut *(&raw mut CON);
        m.x = 0;
        m.y = 0;
    }
}

fn scroll() {
    unsafe {
        let c = &*(&raw const CON);
        let line = (CH * c.pitch) as usize;
        let count = ((c.h - CH) * c.pitch) as usize;
        core::ptr::copy((c.fb as *mut u8).add(line), c.fb as *mut u8, count);
        let m = &mut *(&raw mut CON);
        m.y = c.rows - 1;
        fill(0, m.y * CH, c.w, CH, BG);
    }
}

pub static mut QUIET: bool = false;

pub fn quiet_on() {
    unsafe { core::ptr::write_volatile(&raw mut QUIET, true) };
}

pub fn quiet_off() {
    unsafe { core::ptr::write_volatile(&raw mut QUIET, false) };
    unsafe {
        let c = &mut *(&raw mut CON);
        c.x = 0;
        c.y = 0;
    }
}

pub fn putc(ch: u8) {
    arch::serial_putc(ch);
    unsafe {
        if core::ptr::read_volatile(&raw const QUIET) {
            return;
        }
        let c = &mut *(&raw mut CON);
        if c.fb.is_null() {
            return;
        }
        match ch {
            b'\n' => {
                c.x = 0;
                c.y += 1;
            }
            b'\r' => c.x = 0,
            _ => {
                draw_glyph(c.x * CW, c.y * CH, ch as u32, c.color);
                c.x += 1;
            }
        }
        if c.x >= c.cols {
            c.x = 0;
            c.y += 1;
        }
        if c.y >= c.rows {
            scroll();
        }
    }
}

fn draw_glyph(px: u32, py: u32, code: u32, color: u32) {
    fill(px, py, CW, CH, BG);
    if let Some(g) = glyph(code) {
        for (row, bits) in g.iter().enumerate() {
            if *bits == 0 {
                continue;
            }
            for bit in 0..16u32 {
                if bits & (0x8000 >> bit) != 0 {
                    unsafe {
                        let c = &*(&raw const CON);
                        putpx(((py + row as u32) * c.pitch) as usize + (px + bit) as usize * (BPP / 8) as usize, color);
                    }
                }
            }
        }
    }
}

pub fn puts(s: &str) {
    for b in s.bytes() {
        putc(b);
    }
}

pub fn puts_color(s: &str, color: u32) {
    unsafe {
        let m = &mut *(&raw mut CON);
        m.color = color;
    }
    puts(s);
    unsafe {
        let m = &mut *(&raw mut CON);
        m.color = FG;
    }
}
