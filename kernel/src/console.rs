// wfOS x64 内核 · 文本控制台（帧缓冲 + 串口镜像，16x16 字形）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::arch;
use crate::font::GLYPHS;

pub const BG: u32 = 0x0010_1C_2C;
pub const FG: u32 = 0x00E8_F0FF;
pub const ACC: u32 = 0x0048_C8B0;
pub const CW: u32 = 16;
pub const CH: u32 = 16;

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
        c.pitch = pitch / 4;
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

fn fill(x: u32, y: u32, w: u32, h: u32, color: u32) {
    unsafe {
        let c = &*(&raw const CON);
        if c.fb.is_null() {
            return;
        }
        for yy in y..(y + h).min(c.h) {
            for xx in x..(x + w).min(c.w) {
                *c.fb.add((yy * c.pitch + xx) as usize) = color;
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
        let line = CH * c.pitch;
        let count = (c.h - CH) * c.pitch;
        core::ptr::copy(c.fb.add(line as usize), c.fb, count as usize);
        let m = &mut *(&raw mut CON);
        m.y = c.rows - 1;
        fill(0, m.y * CH, c.w, CH, BG);
    }
}

pub fn putc(ch: u8) {
    arch::serial_putc(ch);
    unsafe {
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
                        *c.fb.add(((py + row as u32) * c.pitch + px + bit) as usize) = color;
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
