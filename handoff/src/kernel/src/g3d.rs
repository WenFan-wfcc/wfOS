// wfOS x64 · 3D 加速渲染器（SSE2 顶点变换 + Z 缓冲 + 双缓冲脏矩形上屏）· WenFan_wfcc
use crate::desktop::Screen;
use core::arch::x86_64::*;

pub const W: usize = 600;
pub const H: usize = 336;

#[link_section = ".bigbss"]
static mut PX: [u32; W * H] = [0; W * H];
#[link_section = ".bigbss"]
static mut ZB: [u16; W * H] = [0; W * H];
static mut ANG: f32 = 0.0;
pub static mut FRAMES: u32 = 0;

const NV: usize = 8;
const V: [(f32, f32, f32); NV] = [
    (-1.0, -1.0, -1.0),
    (1.0, -1.0, -1.0),
    (1.0, 1.0, -1.0),
    (-1.0, 1.0, -1.0),
    (-1.0, -1.0, 1.0),
    (1.0, -1.0, 1.0),
    (1.0, 1.0, 1.0),
    (-1.0, 1.0, 1.0),
];

const NF: usize = 6;
const F: [[usize; 4]; NF] = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 4, 7, 3], [1, 5, 6, 2], [0, 1, 5, 4], [3, 2, 6, 7]];
const FC: [u32; NF] = [0x2E86E8, 0x106BD6, 0x22B573, 0x16A34A, 0xE5A50A, 0xE2493F];

#[inline]
fn mm(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut o = [0.0f32; 16];
    let mut r = 0;
    while r < 4 {
        let mut c = 0;
        while c < 4 {
            let mut s = 0.0;
            let mut k = 0;
            while k < 4 {
                s += a[r * 4 + k] * b[k * 4 + c];
                k += 1;
            }
            o[r * 4 + c] = s;
            c += 1;
        }
        r += 1;
    }
    o
}

fn rot(ax: f32, ay: f32) -> [f32; 16] {
    let (sx, cx) = (sin(ax), cos(ax));
    let (sy, cy) = (sin(ay), cos(ay));
    let rx = [1.0, 0.0, 0.0, 0.0, 0.0, cx, -sx, 0.0, 0.0, sx, cx, 0.0, 0.0, 0.0, 0.0, 1.0];
    let ry = [cy, 0.0, sy, 0.0, 0.0, 1.0, 0.0, 0.0, -sy, 0.0, cy, 0.0, 0.0, 0.0, 0.0, 1.0];
    mm(&rx, &ry)
}

#[inline]
fn fsqrt(v: f32) -> f32 {
    if v <= 0.0 {
        return 0.0;
    }
    let mut x = v;
    let mut i = 0;
    while i < 8 {
        x = 0.5 * (x + v / x);
        i += 1;
    }
    x
}

fn sin(x: f32) -> f32 {
    let mut v = x % 6.2831855;
    if v > 3.1415927 {
        v -= 6.2831855;
    } else if v < -3.1415927 {
        v += 6.2831855;
    }
    let x2 = v * v;
    v * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0)))
}

fn cos(x: f32) -> f32 {
    sin(x + 1.5707963)
}

#[target_feature(enable = "sse2")]
unsafe fn xform(m: &[f32; 16], src: &[(f32, f32, f32); NV], out: &mut [(f32, f32, f32); NV]) {
    let m0 = _mm_loadu_ps(m.as_ptr());
    let m1 = _mm_loadu_ps(m.as_ptr().add(4));
    let m2 = _mm_loadu_ps(m.as_ptr().add(8));
    let mut i = 0;
    while i + 3 < NV {
        let mut t = [_mm_setzero_ps(); 4];
        let mut k = 0;
        while k < 4 {
            let (x, y, z) = src[i + k];
            t[k] = _mm_add_ps(
                _mm_add_ps(_mm_mul_ps(_mm_set1_ps(x), m0), _mm_mul_ps(_mm_set1_ps(y), m1)),
                _mm_add_ps(_mm_mul_ps(_mm_set1_ps(z), m2), _mm_loadu_ps(m.as_ptr().add(12))),
            );
            k += 1;
        }
        let mut arr = [[0.0f32; 4]; 4];
        k = 0;
        while k < 4 {
            _mm_storeu_ps(arr[k].as_mut_ptr(), t[k]);
            k += 1;
        }
        k = 0;
        while k < 4 {
            out[i + k] = (arr[k][0], arr[k][1], arr[k][2]);
            k += 1;
        }
        i += 4;
    }
    while i < NV {
        let (x, y, z) = src[i];
        out[i] = (
            m[0] * x + m[1] * y + m[2] * z + m[3],
            m[4] * x + m[5] * y + m[6] * z + m[7],
            m[8] * x + m[9] * y + m[10] * z + m[11],
        );
        i += 1;
    }
}

fn tri(p: [((f32, f32), f32); 3], c: u32) {
    unsafe {
        let mut minx = W as i32;
        let mut maxx = 0i32;
        let mut miny = H as i32;
        let mut maxy = 0i32;
        let mut i = 0;
        while i < 3 {
            let (x, y) = p[i].0;
            let xi = x as i32;
            let yi = y as i32;
            if xi < minx {
                minx = xi;
            }
            if xi > maxx {
                maxx = xi;
            }
            if yi < miny {
                miny = yi;
            }
            if yi > maxy {
                maxy = yi;
            }
            i += 1;
        }
        if minx < 0 {
            minx = 0;
        }
        if miny < 0 {
            miny = 0;
        }
        if maxx >= W as i32 {
            maxx = W as i32 - 1;
        }
        if maxy >= H as i32 {
            maxy = H as i32 - 1;
        }
        let (x0, y0) = p[0].0;
        let (x1, y1) = p[1].0;
        let (x2, y2) = p[2].0;
        let area = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
        if area.abs() < 0.001 {
            return;
        }
        let inv = 1.0 / area;
        let mut y = miny;
        while y <= maxy {
            let fy = y as f32 + 0.5;
            let mut x = minx;
            while x <= maxx {
                let fx = x as f32 + 0.5;
                let w0 = ((x1 - fx) * (y2 - fy) - (x2 - fx) * (y1 - fy)) * inv;
                let w1 = ((x2 - fx) * (y0 - fy) - (x0 - fx) * (y2 - fy)) * inv;
                let w2 = 1.0 - w0 - w1;
                if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                    let z = w0 * p[0].1 + w1 * p[1].1 + w2 * p[2].1;
                    let zi = (65535.0 * (z / 12.0).max(0.0).min(1.0)) as u16;
                    let k = (y as usize) * W + x as usize;
                    if zi < ZB[k] {
                        ZB[k] = zi;
                        PX[k] = c;
                    }
                }
                x += 1;
            }
            y += 1;
        }
    }
}

pub fn render_at(a: f32) {
    unsafe {
        ANG = a;
        FRAMES = FRAMES.wrapping_add(1);
        let mut y = 0;
        while y < H {
            let t = (y as u32 * 200 / H as u32) as u32;
            let c = ((0x0E + t) << 16) | ((0x18 + t) << 8) | (0x26 + t);
            let mut x = 0;
            while x < W {
                PX[y * W + x] = c;
                ZB[y * W + x] = 0xFFFF;
                x += 1;
            }
            y += 1;
        }
        let m = rot(a * 0.7, a);
        let mut wp = [(0.0f32, 0.0f32, 0.0f32); NV];
        xform(&m, &V, &mut wp);
        let scale = 88.0;
        let mut sp = [((0.0f32, 0.0f32), 0.0f32); NV];
        let mut i = 0;
        while i < NV {
            let (wx, wy, wz) = wp[i];
            let z = wz + 7.2;
            let f = if z < 0.4 { 0.4 } else { z };
            sp[i] = ((W as f32 * 0.5 + wx * scale * 7.0 / f, H as f32 * 0.5 + wy * scale * 7.0 / f), f);
            i += 1;
        }
        let lx = 0.45;
        let ly = -0.72;
        let lz = -0.53;
        let mut f = 0;
        while f < NF {
            let q = F[f];
            let (ax, ay, az) = wp[q[0]];
            let (bx, by, bz) = wp[q[1]];
            let (cx, cy, cz) = wp[q[3]];
            let mut nx = (by - ay) * (cz - az) - (bz - az) * (cy - ay);
            let mut ny = (bz - az) * (cx - ax) - (bx - ax) * (cz - az);
            let mut nz = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
            let nl = fsqrt(nx * nx + ny * ny + nz * nz);
            if nl < 0.0001 {
                f += 1;
                continue;
            }
            nx /= nl;
            ny /= nl;
            nz /= nl;
            let dif = (nx * lx + ny * ly + nz * lz).abs().max(0.15);
            let k = 0.45 + 0.55 * dif;
            let base = FC[f];
            let r = ((base >> 16 & 255) as f32 * k) as u32;
            let g = ((base >> 8 & 255) as f32 * k) as u32;
            let b = ((base & 255) as f32 * k) as u32;
            let c = (r.min(255) << 16) | (g.min(255) << 8) | b.min(255);
            tri([(sp[q[0]].0, sp[q[0]].1), (sp[q[1]].0, sp[q[1]].1), (sp[q[2]].0, sp[q[2]].1)], c);
            tri([(sp[q[0]].0, sp[q[0]].1), (sp[q[2]].0, sp[q[2]].1), (sp[q[3]].0, sp[q[3]].1)], c);
            f += 1;
        }
    }
}

pub fn blit_to(g: &Screen, x: i32, y: i32) {
    unsafe {
        g.blit(x, y, W as i32, H as i32, &PX);
    }
}

pub fn render() {
    render_at(0.72);
}

pub fn angle() -> f32 {
    unsafe { ANG }
}
