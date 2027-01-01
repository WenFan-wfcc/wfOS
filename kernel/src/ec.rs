const K: usize = 6;
type L = [u64; K];

#[derive(Clone, Copy)]
pub struct Mod {
    pub p: L,
    pub k: usize,
    pub n0: u64,
    pub one: L,
    pub r2: L,
}

fn cmp(a: &L, b: &L, k: usize) -> i32 {
    let mut i = k;
    while i > 0 {
        i -= 1;
        if a[i] != b[i] {
            return if a[i] > b[i] { 1 } else { -1 };
        }
    }
    0
}

fn subr(a: &mut L, b: &L, k: usize) {
    let mut borrow = 0u64;
    for i in 0..k {
        let (d1, b1) = a[i].overflowing_sub(b[i]);
        let (d2, b2) = d1.overflowing_sub(borrow);
        a[i] = d2;
        borrow = (b1 as u64) | (b2 as u64);
    }
}

fn addm(a: &L, b: &L, m: &Mod) -> L {
    let mut r = [0u64; K];
    let mut carry = 0u64;
    for i in 0..m.k {
        let (s1, c1) = a[i].overflowing_add(b[i]);
        let (s2, c2) = s1.overflowing_add(carry);
        r[i] = s2;
        carry = (c1 as u64) | (c2 as u64);
    }
    if carry != 0 || cmp(&r, &m.p, m.k) >= 0 {
        subr(&mut r, &m.p, m.k);
    }
    r
}

fn subm(a: &L, b: &L, m: &Mod) -> L {
    let mut r = *a;
    let mut borrow = 0u64;
    for i in 0..m.k {
        let (d1, b1) = r[i].overflowing_sub(b[i]);
        let (d2, b2) = d1.overflowing_sub(borrow);
        r[i] = d2;
        borrow = (b1 as u64) | (b2 as u64);
    }
    if borrow != 0 {
        let mut carry = 0u64;
        for i in 0..m.k {
            let (s1, c1) = r[i].overflowing_add(m.p[i]);
            let (s2, c2) = s1.overflowing_add(carry);
            r[i] = s2;
            carry = (c1 as u64) | (c2 as u64);
        }
    }
    r
}

fn n0inv(p: &L, k: usize) -> u64 {
    let mut inv = 1u64;
    for _ in 0..6 {
        inv = inv.wrapping_mul(2u64.wrapping_sub(p[0].wrapping_mul(inv)));
    }
    inv = inv.wrapping_neg();
    let _ = k;
    inv
}

fn mmul(a: &L, b: &L, m: &Mod) -> L {
    let k = m.k;
    let mut t = [0u64; K + 2];
    for i in 0..k {
        let mut c = 0u64;
        for j in 0..k {
            let s = t[j] as u128 + (a[j] as u128) * (b[i] as u128) + c as u128;
            t[j] = s as u64;
            c = (s >> 64) as u64;
        }
        let s = t[k] as u128 + c as u128;
        t[k] = s as u64;
        t[k + 1] = (s >> 64) as u64;
        let u = t[0].wrapping_mul(m.n0);
        let mut c2 = 0u64;
        for j in 0..k {
            let s = t[j] as u128 + (u as u128) * (m.p[j] as u128) + c2 as u128;
            t[j] = s as u64;
            c2 = (s >> 64) as u64;
        }
        let s = t[k] as u128 + c2 as u128;
        t[k] = s as u64;
        let hi = ((s >> 64) as u64).wrapping_add(t[k + 1]);
        for j in 0..k {
            t[j] = t[j + 1];
        }
        t[k] = hi;
        t[k + 1] = 0;
    }
    let mut r = [0u64; K];
    r[..k].copy_from_slice(&t[..k]);
    if t[k] != 0 || cmp(&r, &m.p, k) >= 0 {
        subr(&mut r, &m.p, k);
    }
    r
}
fn to_m(a: &L, m: &Mod) -> L {
    mmul(a, &m.r2, m)
}

fn from_m(a: &L, m: &Mod) -> L {
    let mut one = [0u64; K];
    one[0] = 1;
    mmul(a, &one, m)
}

fn mpow(a: &L, e: &L, m: &Mod) -> L {
    let mut r = m.one;
    let mut i = m.k * 64;
    while i > 0 {
        i -= 1;
        r = mmul(&r, &r, m);
        if (e[i / 64] >> (i % 64)) & 1 == 1 {
            r = mmul(&r, a, m);
        }
    }
    r
}

fn minv(a: &L, m: &Mod) -> L {
    let mut e = m.p;
    let mut borrow = 2u64;
    for i in 0..m.k {
        let (d, b) = e[i].overflowing_sub(borrow);
        e[i] = d;
        borrow = b as u64;
        if borrow == 0 {
            break;
        }
    }
    mpow(a, &e, m)
}

pub fn build(p: L, k: usize) -> Mod {
    let mut base = [0u64; K];
    base[0] = 1;
    let tmp = Mod { p, k, n0: 0, one: base, r2: [0u64; K] };
    let mut cur = base;
    for _ in 0..(64 * k) {
        cur = addm(&cur, &cur, &tmp);
    }
    let mut r2 = cur;
    for _ in 0..(64 * k) {
        r2 = addm(&r2, &r2, &tmp);
    }
    Mod { p, k, n0: n0inv(&p, k), one: cur, r2 }
}

#[derive(Clone, Copy)]
pub struct Pt {
    pub x: L,
    pub y: L,
    pub inf: bool,
}

const INF: Pt = Pt { x: [0u64; K], y: [0u64; K], inf: true };

fn pdbl(a: &Pt, f: &Mod, b: &L) -> Pt {
    if a.inf || (a.y[0] == 0 && a.y[1] == 0 && a.y[2] == 0 && a.y[3] == 0 && a.y[4] == 0 && a.y[5] == 0) {
        return INF;
    }
    let yy = mmul(&a.y, &a.y, f);
    let x2 = mmul(&a.x, &a.x, f);
    let mut num = addm(&x2, &x2, f);
    num = addm(&num, &x2, f);
    let mut three = [0u64; K];
    three[0] = 3;
    let three_m = to_m(&three, f);
    let a3 = subm(&num, &three_m, f);
    let den = addm(&a.y, &a.y, f);
    let lam = mmul(&a3, &minv(&den, f), f);
    let mut x3 = mmul(&lam, &lam, f);
    x3 = subm(&x3, &a.x, f);
    x3 = subm(&x3, &a.x, f);
    let mut y3 = subm(&a.x, &x3, f);
    y3 = mmul(&lam, &y3, f);
    y3 = subm(&y3, &a.y, f);
    Pt { x: x3, y: y3, inf: false }
}

fn padd(a: &Pt, q: &Pt, f: &Mod) -> Pt {
    if a.inf {
        return *q;
    }
    if q.inf {
        return *a;
    }
    if cmp(&a.x, &q.x, f.k) == 0 {
        if cmp(&a.y, &q.y, f.k) == 0 {
            return pdbl(a, f, &[0u64; K]);
        }
        return INF;
    }
    let dy = subm(&q.y, &a.y, f);
    let dx = subm(&q.x, &a.x, f);
    let lam = mmul(&dy, &minv(&dx, f), f);
    let mut x3 = mmul(&lam, &lam, f);
    x3 = subm(&x3, &a.x, f);
    x3 = subm(&x3, &q.x, f);
    let mut y3 = subm(&a.x, &x3, f);
    y3 = mmul(&lam, &y3, f);
    y3 = subm(&y3, &a.y, f);
    Pt { x: x3, y: y3, inf: false }
}

fn pmul(k: &L, p: &Pt, f: &Mod) -> Pt {
    let mut r = INF;
    let mut i = f.k * 64;
    while i > 0 {
        i -= 1;
        r = pdbl(&r, f, &[0u64; K]);
        if (k[i / 64] >> (i % 64)) & 1 == 1 {
            r = padd(&r, p, f);
        }
    }
    r
}

pub fn p256() -> Mod {
    build(
        [
            0xFFFF_FFFF_FFFF_FFFF,
            0x0000_0000_FFFF_FFFF,
            0x0000_0000_0000_0000,
            0xFFFF_FFFF_0000_0001,
            0,
            0,
        ],
        4,
    )
}

pub fn p256_n() -> Mod {
    build(
        [
            0xF3B9_CAC2_FC63_2551,
            0xBCE6_FAAD_A717_9E84,
            0xFFFF_FFFF_FFFF_FFFF,
            0xFFFF_FFFF_0000_0000,
            0xFFFF_FFFF_FFFF_FFFF,
            0xFFFF_FFFF_FFFF_FFFF,
        ],
        4,
    )
}

pub const P256_B: L = [
    0x3BCE_3C3E_27D2_604B,
    0x651D_06B0_CC53_B0F6,
    0xB3EB_BD55_7698_86BC,
    0x5AC6_35D8_AA3A_93E7,
    0,
    0,
];

pub const P256_GX: L = [
    0xF4A1_3945_D898_C296,
    0x7703_7D81_2DEB_33A0,
    0xF8BC_E6E5_63A4_40F2,
    0x6B17_D1F2_E12C_4247,
    0,
    0,
];

pub const P256_GY: L = [
    0xCBB6_4068_37BF_51F5,
    0x2BCE_3357_6B31_5ECE,
    0x8EE7_EB4A_7C0F_9E16,
    0x4FE3_42E2_FE1A_7F9B,
    0,
    0,
];

fn be(d: &[u8]) -> L {
    let mut r = [0u64; K];
    let mut i = 0;
    while i < d.len() {
        let j = d.len() - 1 - i;
        r[i / 8] |= (d[j] as u64) << ((i % 8) * 8);
        i += 1;
    }
    r
}

pub fn verify_p256(qx: &[u8], qy: &[u8], hash: &[u8], r: &[u8], s: &[u8]) -> bool {
    if qx.len() != 32 || qy.len() != 32 || r.len() != 32 || s.len() != 32 {
        return false;
    }
    let f = p256();
    let nf = p256_n();
    let gx = to_m(&P256_GX, &f);
    let gy = to_m(&P256_GY, &f);
    let qx = to_m(&be(qx), &f);
    let qy = to_m(&be(qy), &f);
    let g = Pt { x: gx, y: gy, inf: false };
    let q = Pt { x: qx, y: qy, inf: false };
    let rr = be(r);
    let ss = be(s);
    let mut z = [0u8; 32];
    let m = hash.len().min(32);
    z[..m].copy_from_slice(&hash[..m]);
    let e = be(&z);
    let w = minv(&to_m(&ss, &nf), &nf);
    let u1 = mmul(&to_m(&e, &nf), &w, &nf);
    let u2 = mmul(&to_m(&rr, &nf), &w, &nf);
    let u1 = from_m(&u1, &nf);
    let u2 = from_m(&u2, &nf);
    let p1 = pmul(&u1, &g, &f);
    let p2 = pmul(&u2, &q, &f);
    let sum = padd(&p1, &p2, &f);
    if sum.inf {
        return false;
    }
    let x = from_m(&sum.x, &f);
    let xx = if cmp(&x, &nf.p, nf.k) >= 0 { subm(&x, &nf.p, &nf) } else { x };
    cmp(&xx, &rr, nf.k) == 0
}

pub fn selftest() -> u8 {
    let pt: [u8; 65] = [
        0x04, 0x03, 0x51, 0x3c, 0xcd, 0x45, 0xf5, 0xd4, 0xee, 0x1e, 0x5c, 0x0a, 0x1a, 0x2c, 0x35, 0xc2,
        0xf8, 0xb6, 0xbb, 0x37, 0x57, 0x87, 0xf0, 0x97, 0xf8, 0x5c, 0x33, 0x3d, 0xdb, 0x92, 0x95, 0x65,
        0x44, 0x52, 0x6a, 0x97, 0xe1, 0x95, 0x01, 0x33, 0x46, 0x04, 0x60, 0x55, 0x9b, 0x70, 0x59, 0xc8,
        0x66, 0xad, 0x41, 0x70, 0x92, 0xd4, 0xad, 0xac, 0xc6, 0x8a, 0x49, 0x55, 0x18, 0xf3, 0x57, 0x6b,
        0xa5,
    ];
    let sig: [u8; 71] = [
        0x30, 0x45, 0x02, 0x21, 0x00, 0x80, 0xe7, 0xa4, 0x02, 0x12, 0x93, 0xc5, 0x56, 0x2c, 0x63, 0x62,
        0x5e, 0xb8, 0x22, 0xc4, 0xba, 0x6b, 0xcb, 0xa8, 0x6e, 0x88, 0x62, 0x50, 0xbd, 0x00, 0x12, 0x44,
        0xbf, 0x08, 0xbb, 0xf9, 0xfb, 0x02, 0x20, 0x7f, 0x65, 0x66, 0xd2, 0x44, 0xe3, 0x26, 0xd0, 0x92,
        0xf8, 0xdf, 0x21, 0xe8, 0x7c, 0x90, 0xf7, 0x82, 0x86, 0x83, 0x1d, 0x3b, 0xc6, 0x01, 0x1c, 0xcd,
        0x88, 0xd4, 0x48, 0xfb, 0x17, 0x49, 0x42,
    ];
    let hash: [u8; 32] = [
        0x91, 0x31, 0x6f, 0x3f, 0x6e, 0x3d, 0xd0, 0xea, 0xe0, 0x9e, 0x06, 0x08, 0xfb, 0xd7, 0x43, 0x5a,
        0x36, 0xd6, 0x82, 0xc5, 0xfa, 0x11, 0x23, 0xb4, 0xcb, 0x2a, 0xe8, 0x6b, 0x40, 0xdb, 0xfa, 0x34,
    ];
    let rs = match der_rs(&sig) {
        Some(v) => v,
        None => return 1,
    };
    if !verify_p256(&pt[1..33], &pt[33..65], &hash, &rs[..32], &rs[32..]) {
        return 2;
    }
    let mut bad = rs;
    bad[0] ^= 1;
    if verify_p256(&pt[1..33], &pt[33..65], &hash, &bad[..32], &bad[32..]) {
        return 3;
    }
    0
}

pub fn der_rs(sig: &[u8]) -> Option<[u8; 64]> {
    if sig.len() < 8 || sig[0] != 0x30 {
        return None;
    }
    let mut i = 2usize;
    if sig[1] & 0x80 != 0 {
        i = 2 + (sig[1] & 0x7f) as usize;
    }
    let mut out = [0u8; 64];
    let mut k = 0;
    let mut j = i;
    while j < sig.len() && k < 2 {
        if sig[j] != 0x02 {
            return None;
        }
        let ln = sig[j + 1] as usize;
        let start = j + 2;
        if start + ln > sig.len() {
            return None;
        }
        let mut d = &sig[start..start + ln];
        while !d.is_empty() && d[0] == 0 {
            d = &d[1..];
        }
        if d.len() > 32 {
            return None;
        }
        out[k * 32 + (32 - d.len())..k * 32 + 32].copy_from_slice(d);
        k += 1;
        j = start + ln;
    }
    if k != 2 {
        return None;
    }
    Some(out)
}
