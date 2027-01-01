
pub fn glyph(c: u32) -> Option<&'static [u16; 16]> {
    let mut lo = 0usize;
    let mut hi = GLYPHS.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if GLYPHS[mid].0 == c {
            return Some(&GLYPHS[mid].1);
        }
        if GLYPHS[mid].0 < c {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

pub fn is_wide(c: u32) -> bool {
    c >= 0x1100
}

pub fn advance(c: u32) -> i32 {
    if is_wide(c) {
        16
    } else {
        8
    }
}

pub fn next_char(t: &[u8], i: &mut usize) -> u32 {
    if *i >= t.len() {
        return 0;
    }
    let b0 = t[*i] as u32;
    if b0 < 0x80 {
        *i += 1;
        return b0;
    }
    if b0 >= 0xF0 && *i + 4 <= t.len() {
        let c = ((b0 & 0x07) << 18) | (((t[*i + 1] as u32) & 0x3F) << 12)
            | (((t[*i + 2] as u32) & 0x3F) << 6) | ((t[*i + 3] as u32) & 0x3F);
        *i += 4;
        return c;
    }
    if b0 >= 0xE0 && *i + 3 <= t.len() {
        let c = ((b0 & 0x0F) << 12) | (((t[*i + 1] as u32) & 0x3F) << 6) | ((t[*i + 2] as u32) & 0x3F);
        *i += 3;
        return c;
    }
    if b0 >= 0xC0 && *i + 2 <= t.len() {
        let c = ((b0 & 0x1F) << 6) | ((t[*i + 1] as u32) & 0x3F);
        *i += 2;
        return c;
    }
    *i += 1;
    b0
}

pub fn text_width(t: &[u8]) -> i32 {
    let mut i = 0;
    let mut w = 0;
    while i < t.len() {
        let c = next_char(t, &mut i);
        w += advance(c);
    }
    w
}

fn blit(paint: &mut dyn FnMut(i32, i32), t: &[u8], x: i32, y: i32) -> i32 {
    let mut i = 0;
    let mut cx = x;
    while i < t.len() {
        let c = next_char(t, &mut i);
        if c == b'\n' as u32 {
            cx = x;
            continue;
        }
        if let Some(g) = glyph(c) {
            for row in 0..16 {
                let bits = g[row];
                if bits == 0 {
                    continue;
                }
                for col in 0..16 {
                    if bits & (0x8000 >> col) != 0 {
                        paint(cx + col, y + row as i32);
                    }
                }
            }
        }
        cx += advance(c);
    }
    cx - x
}
