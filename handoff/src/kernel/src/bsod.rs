// wfOS x64 · 简洁故障屏（蓝屏）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::console::{self, CON};
use crate::font;

const BG: u32 = 0x0010_369C;
const FG: u32 = 0x00FFFFFF;
const SOFT: u32 = 0x00C9DDFF;
const WARN: u32 = 0x00FFD166;
const RULE: u32 = 0x004A82D8;

fn glyph_big(px: i32, py: i32, ch: char, color: u32, sc: i32) {
    if px < 0 || py < 0 {
        return;
    }
    if let Some(g) = font::glyph(ch as u32) {
        let mut row = 0usize;
        while row < 16 {
            let bits = g[row];
            if bits != 0 {
                let mut bit = 0u32;
                while bit < 16 {
                    if bits & (0x8000 >> bit) != 0 {
                        console::fill(
                            (px + bit as i32 * sc) as u32,
                            (py + row as i32 * sc) as u32,
                            sc as u32,
                            sc as u32,
                            color,
                        );
                    }
                    bit += 1;
                }
            }
            row += 1;
        }
    }
}

fn text(x: i32, y: i32, s: &str, color: u32, sc: i32, max_x: i32) {
    let mut cx = x;
    for ch in s.chars() {
        if cx + 16 * sc > max_x {
            break;
        }
        glyph_big(cx, y, ch, color, sc);
        cx += 16 * sc;
    }
}

fn serial_line(s: &str) {
    for b in s.bytes() {
        crate::arch::serial_putc(b);
    }
    crate::arch::serial_putc(b'\n');
}

fn halt() -> ! {
    loop {
        unsafe { core::arch::asm!("cli", "hlt") };
    }
}

fn show_at_impl(stop: &str, detail: &str) -> ! {
    unsafe { core::arch::asm!("cli") };
    serial_line("=== wfOS STOP ===");
    serial_line(stop);
    serial_line(detail);
    unsafe {
        if !CON.fb.is_null() && CON.pitch > 0 && CON.w > 0 && CON.h > 0 {
            let w = CON.w as i32;
            let h = CON.h as i32;
            console::fill(0, 0, CON.w, CON.h, BG);
            // 左侧窄色条，保持远看也能一眼识别是故障屏
            console::fill(0, 0, 8, CON.h, 0x002F7BFF);
            let big = if w >= 1800 { 6 } else if w >= 1100 { 5 } else { 4 };
            let title = if w >= 1800 { 3 } else { 2 };
            let body = if w >= 1800 { 2 } else { 1 };
            let mx = (w / 10).max(48);
            let top = (h / 7).max(48);
            text(mx, top, ":(", FG, big, w - mx);
            let mut y = top + 16 * big + 28;
            text(mx, y, "文凡 OS 遇到了问题", FG, title, w - mx);
            y += 16 * title + 22;
            text(mx, y, "系统已停止运行，重启后可继续使用。", SOFT, body, w - mx);
            y += 16 * body + 34;
            console::fill(mx as u32, y as u32, (w - mx * 2).max(0) as u32, 2, RULE);
            y += 28;
            text(mx, y, "停止代码", SOFT, body, w - mx);
            y += 16 * body + 8;
            text(mx, y, stop, WARN, title, w - mx);
            y += 16 * title + 18;
            text(mx, y, detail, FG, body, w - mx);
            let fy = h - (h / 8).max(64);
            text(mx, fy, "未保存的内容可能丢失。请长按电源键重启。", SOFT, body, w - mx);
        }
    }
    halt()
}

pub fn show_at(stop: &str, file: &str, line: u32) -> ! {
    let mut buf = [0u8; 128];
    let fb = file.as_bytes();
    let n0 = fb.len().min(88);
    buf[..n0].copy_from_slice(&fb[..n0]);
    let mut n = n0;
    buf[n] = b':';
    n += 1;
    let mut d = [0u8; 10];
    let mut dn = 0usize;
    let mut v = line;
    if v == 0 {
        d[0] = b'0';
        dn = 1;
    } else {
        while v > 0 && dn < 10 {
            d[dn] = b'0' + (v % 10) as u8;
            v /= 10;
            dn += 1;
        }
    }
    while dn > 0 && n + 1 < buf.len() {
        dn -= 1;
        buf[n] = d[dn];
        n += 1;
    }
    let detail = core::str::from_utf8(&buf[..n]).unwrap_or("unknown");
    show_at_impl(stop, detail)
}

pub fn show(stop: &str, detail: &str) -> ! {
    show_at_impl(stop, detail)
}

/// 内核态 CPU 异常（由 entry.asm 的内核故障分支在切换干净栈后调用）。
#[no_mangle]
pub extern "C" fn wf_fault_stop() -> ! {
    show("CPU_EXCEPTION", "内核态异常，系统已停止")
}
