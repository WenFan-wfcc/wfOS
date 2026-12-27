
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
    let b = t[*i];
    if b < 0x80 {
        *i += 1;
        return b as u32;
    }
    let mut n = 1usize;
    while *i + n < t.len() && t[*i + n] & 0xC0 == 0x80 {
        n += 1;
    }
    let s = core::str::from_utf8(&t[*i..(*i + n).min(t.len())]).unwrap_or("?");
    *i += n;
    s.chars().next().unwrap_or('?') as u32
}

pub fn text_width(t: &[u8]) -> i32 {
    let mut i = 0usize;
    let mut w = 0i32;
    while i < t.len() {
        let c = next_char(t, &mut i);
        if c == b'\n' as u32 {
            continue;
        }
        w += advance(c);
    }
    w
}

pub fn blit(paint: &mut dyn FnMut(i32, i32), t: &[u8], x: i32, y: i32) -> i32 {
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
