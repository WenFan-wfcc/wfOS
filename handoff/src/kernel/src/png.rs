// wfOS x64 · PNG 解码（8 位灰/RGB/RGBA/调色板）· WenFan_wfcc
use crate::inflate;

pub const MAXW: usize = 1024;
pub const MAXH: usize = 768;
#[link_section = ".bigbss"]
static mut ZBUF: [u8; 262144] = [0; 262144];
#[link_section = ".bigbss"]
static mut RAW: [u8; MAXW * MAXH * 4 + MAXH] = [0; MAXW * MAXH * 4 + MAXH];
#[link_section = ".bigbss"]
pub static mut PIX: [u32; MAXW * MAXH] = [0; MAXW * MAXH];
#[link_section = ".bigbss"]
pub static mut IW: usize = 0;
#[link_section = ".bigbss"]
pub static mut IH: usize = 0;
#[link_section = ".bigbss"]
static mut PAL: [u32; 256] = [0; 256];

fn be32(d: &[u8], o: usize) -> usize {
    (d[o] as usize) << 24 | (d[o + 1] as usize) << 16 | (d[o + 2] as usize) << 8 | d[o + 3] as usize
}

pub fn decode(data: &[u8]) -> bool {
    if data.len() < 33 || &data[1..4] != b"PNG" {
        return false;
    }
    let mut w = 0usize;
    let mut h = 0usize;
    let mut bd = 0u8;
    let mut ct = 0u8;
    let mut zl = 0usize;
    let mut o = 8;
    'z: while o + 8 <= data.len() {
        let len = be32(data, o);
        let ty = &data[o + 4..o + 8];
        let p = o + 8;
        if p + len > data.len() {
            return false;
        }
        if ty == b"IHDR" {
            w = be32(data, p);
            h = be32(data, p + 4);
            bd = data[p + 8];
            ct = data[p + 9];
            if data[p + 12] != 0 {
                return false;
            }
        } else if ty == b"PLTE" {
            let mut i = 0;
            while i + 2 < len && i < 768 {
                unsafe { PAL[i / 3] = (data[p + i] as u32) << 16 | (data[p + i + 1] as u32) << 8 | data[p + i + 2] as u32 };
                i += 3;
            }
        } else if ty == b"IDAT" {
            let mut q = o;
            unsafe {
                while q + 8 <= data.len() {
                    let l2 = be32(data, q);
                    if &data[q + 4..q + 8] != b"IDAT" || q + 8 + l2 > data.len() || zl + l2 > ZBUF.len() {
                        break;
                    }
                    ZBUF[zl..zl + l2].copy_from_slice(&data[q + 8..q + 8 + l2]);
                    zl += l2;
                    q += 12 + l2;
                }
            }
            break 'z;
        }
        o = p + len + 4;
    }
    if w == 0 || h == 0 || w > MAXW || h > MAXH || bd != 8 || zl == 0 {
        return false;
    }
    let ch = match ct {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        _ => 4,
    };
    let stride = w * ch;
    let need = (stride + 1) * h;
    unsafe {
        let got = match inflate::zlib(&ZBUF[0..zl], &mut RAW[0..need]) {
            Some(n) => n,
            None => return false,
        };
        if got != need {
            return false;
        }
        unfilter(&mut RAW[0..need], stride, h, ch);
        let mut y = 0;
        while y < h {
            let mut x = 0;
            while x < w {
                let s = y * (stride + 1) + 1 + x * ch;
                let px = match ch {
                    1 => {
                        if ct == 3 {
                            let i = RAW[s] as usize;
                            PAL[i] | 0xFF00_0000
                        } else {
                            let v = RAW[s] as u32;
                            v << 16 | v << 8 | v
                        }
                    }
                    2 => {
                        let v = RAW[s] as u32;
                        v << 16 | v << 8 | v
                    }
                    _ => (RAW[s] as u32) << 16 | (RAW[s + 1] as u32) << 8 | RAW[s + 2] as u32,
                };
                PIX[y * w + x] = px;
                x += 1;
            }
            y += 1;
        }
        IW = w;
        IH = h;
    }
    true
}

fn paeth(a: i32, b: i32, c: i32) -> u8 {
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

fn unfilter(d: &mut [u8], stride: usize, h: usize, ch: usize) {
    let mut y = 0;
    while y < h {
        let f = d[y * (stride + 1)];
        let base = y * (stride + 1) + 1;
        let prev = if y > 0 { (y - 1) * (stride + 1) + 1 } else { 0 };
        let mut x = 0;
        while x < stride {
            let raw = d[base + x] as i32;
            let a = if x >= ch { d[base + x - ch] as i32 } else { 0 };
            let b = if y > 0 { d[prev + x] as i32 } else { 0 };
            let c = if y > 0 && x >= ch { d[prev + x - ch] as i32 } else { 0 };
            let v = match f {
                1 => raw + a,
                2 => raw + b,
                3 => raw + (a + b) / 2,
                4 => raw + paeth(a, b, c) as i32,
                _ => raw,
            };
            d[base + x] = v as u8;
            x += 1;
        }
        y += 1;
    }
}
