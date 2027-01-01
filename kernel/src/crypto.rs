// wfOS x64 · 密码学底层（SHA-256 / HMAC / TLS1.2 PRF / AES-128-GCM / X25519）· WenFan_wfcc
use crate::desktop::{slog, sloghex};

pub fn sha256(msg: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bitlen = (msg.len() as u64) * 8;
    let mut w = [0u32; 64];
    let total = msg.len();
    let blocks = (total + 9 + 63) / 64;
    let mut bi = 0;
    while bi < blocks {
        let base = bi * 64;
        let mut i = 0;
        while i < 64 {
            let idx = base + i;
            let b = if idx < total {
                msg[idx]
            } else if idx == total {
                0x80
            } else if idx >= blocks * 64 - 8 {
                let lb = (bitlen).to_be_bytes();
                lb[(idx - (blocks * 64 - 8)) & 7]
            } else {
                0
            };
            w[i >> 2] = (w[i >> 2] << 8) | b as u32;
            i += 1;
        }
        let mut i = 16;
        while i < 64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
            i += 1;
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        let mut i = 0;
        while i < 64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
            i += 1;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
        bi += 1;
        let mut k = 0;
        while k < 64 {
            w[k] = 0;
            k += 1;
        }
    }
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 8 {
        let b = h[i].to_be_bytes();
        out[i * 4] = b[0];
        out[i * 4 + 1] = b[1];
        out[i * 4 + 2] = b[2];
        out[i * 4 + 3] = b[3];
        i += 1;
    }
    out
}

pub fn hmac(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        let hk = sha256(key);
        k[..32].copy_from_slice(&hk);
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ip = [0u8; 64];
    let mut op = [0u8; 64];
    let mut i = 0;
    while i < 64 {
        ip[i] = k[i] ^ 0x36;
        op[i] = k[i] ^ 0x5c;
        i += 1;
    }
    let mut inner = [0u8; 64 + 512];
    inner[..64].copy_from_slice(&ip);
    let m = msg.len().min(512);
    inner[64..64 + m].copy_from_slice(&msg[..m]);
    let ih = sha256(&inner[..64 + m]);
    let mut outer = [0u8; 96];
    outer[..64].copy_from_slice(&op);
    outer[64..96].copy_from_slice(&ih);
    sha256(&outer)
}

pub fn prf(secret: &[u8], label: &[u8], seed: &[u8], out: &mut [u8]) {
    let mut lb = [0u8; 256];
    let n = label.len().min(96);
    lb[..n].copy_from_slice(&label[..n]);
    let s = seed.len().min(128);
    lb[n..n + s].copy_from_slice(&seed[..s]);
    let lab = &lb[..n + s];
    let mut a = hmac(secret, lab);
    let mut pos = 0;
    let mut tmp = [0u8; 64 + 256];
    while pos < out.len() {
        tmp[..32].copy_from_slice(&a);
        let n2 = lab.len().min(256 - 32);
        tmp[32..32 + n2].copy_from_slice(&lab[..n2]);
        let blk = hmac(secret, &tmp[..32 + n2]);
        let c = (out.len() - pos).min(32);
        out[pos..pos + c].copy_from_slice(&blk[..c]);
        pos += c;
        a = hmac(secret, &a);
    }
}

fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p = 0u8;
    let mut i = 0;
    while i < 8 {
        if b & 1 != 0 {
            p ^= a;
        }
        let hi = a & 0x80;
        a <<= 1;
        if hi != 0 {
            a ^= 0x1b;
        }
        b >>= 1;
        i += 1;
    }
    p
}

fn gf_inv(a: u8) -> u8 {
    let mut r = 1u8;
    let mut i = 0;
    while i < 254 {
        r = gf_mul(r, a);
        i += 1;
    }
    r
}

pub struct Aes {
    rk: [u8; 176],
    sbox: [u8; 256],
}

impl Aes {
    pub fn new(key: &[u8; 16]) -> Aes {
        let mut s = [0u8; 256];
        let mut i = 0;
        while i < 256 {
            let b = gf_inv(i as u8);
            let r = |n: u32| -> u8 { b.rotate_left(n) };
            s[i] = b ^ r(1) ^ r(2) ^ r(3) ^ r(4) ^ 0x63;
            i += 1;
        }
        let mut rk = [0u8; 176];
        rk[..16].copy_from_slice(key);
        let mut got = 16;
        let mut rcon = 1u8;
        while got < 176 {
            let mut t = [rk[got - 4], rk[got - 3], rk[got - 2], rk[got - 1]];
            if got % 16 == 0 {
                let t0 = t[0];
                t[0] = s[t[1] as usize] ^ rcon;
                t[1] = s[t[2] as usize];
                t[2] = s[t[3] as usize];
                t[3] = s[t0 as usize];
                rcon = gf_mul(rcon, 2);
            }
            let mut j = 0;
            while j < 4 {
                rk[got] = rk[got - 16] ^ t[j];
                got += 1;
                j += 1;
            }
        }
        Aes { rk, sbox: s }
    }

    fn add_rk(&self, st: &mut [u8; 16], r: usize) {
        let mut i = 0;
        while i < 16 {
            st[i] ^= self.rk[r * 16 + i];
            i += 1;
        }
    }

    fn sub_bytes(&self, st: &mut [u8; 16]) {
        let mut i = 0;
        while i < 16 {
            st[i] = self.sbox[st[i] as usize];
            i += 1;
        }
    }

    fn shift_rows(st: &mut [u8; 16]) {
        let t = *st;
        let m = [
            (0, 0),
            (1, 5),
            (2, 10),
            (3, 15),
            (4, 4),
            (5, 9),
            (6, 14),
            (7, 3),
            (8, 8),
            (9, 13),
            (10, 2),
            (11, 7),
            (12, 12),
            (13, 1),
            (14, 6),
            (15, 11),
        ];
        let mut i = 0;
        while i < 16 {
            st[i] = t[m[i].1];
            i += 1;
        }
    }

    fn mix_cols(&self, st: &mut [u8; 16]) {
        let mut c = 0;
        while c < 4 {
            let a0 = st[c * 4];
            let a1 = st[c * 4 + 1];
            let a2 = st[c * 4 + 2];
            let a3 = st[c * 4 + 3];
            st[c * 4] = gf_mul(a0, 2) ^ gf_mul(a1, 3) ^ a2 ^ a3;
            st[c * 4 + 1] = a0 ^ gf_mul(a1, 2) ^ gf_mul(a2, 3) ^ a3;
            st[c * 4 + 2] = a0 ^ a1 ^ gf_mul(a2, 2) ^ gf_mul(a3, 3);
            st[c * 4 + 3] = gf_mul(a0, 3) ^ a1 ^ a2 ^ gf_mul(a3, 2);
            c += 1;
        }
    }

    pub fn block(&self, inp: &[u8; 16]) -> [u8; 16] {
        let mut st = *inp;
        self.add_rk(&mut st, 0);
        let mut r = 1;
        while r < 10 {
            self.sub_bytes(&mut st);
            Aes::shift_rows(&mut st);
            self.mix_cols(&mut st);
            self.add_rk(&mut st, r);
            r += 1;
        }
        self.sub_bytes(&mut st);
        Aes::shift_rows(&mut st);
        self.add_rk(&mut st, 10);
        st
    }
}

fn ghash_mul(x: &mut [u64; 2], h: &[u64; 2]) {
    let mut z = [0u64; 2];
    let mut v = *h;
    let mut i = 0;
    while i < 128 {
        let bit = (x[i / 64] >> (63 - (i % 64))) & 1;
        if bit == 1 {
            z[0] ^= v[0];
            z[1] ^= v[1];
        }
        let lsb = v[1] & 1;
        v[1] = (v[1] >> 1) | (v[0] << 63);
        v[0] >>= 1;
        if lsb == 1 {
            v[0] ^= 0xe100000000000000;
        }
        i += 1;
    }
    *x = z;
}

fn gcm_xor(key: &[u8; 16], iv: &[u8; 12], data: &mut [u8]) {
    let aes = Aes::new(key);
    let mut j0 = [0u8; 16];
    j0[..12].copy_from_slice(iv);
    j0[15] = 1;
    let mut ctr = 2u32;
    let mut off = 0;
    while off < data.len() {
        let mut cb = j0;
        cb[12] = (ctr >> 24) as u8;
        cb[13] = (ctr >> 16) as u8;
        cb[14] = (ctr >> 8) as u8;
        cb[15] = ctr as u8;
        let ks = aes.block(&cb);
        let n = (data.len() - off).min(16);
        let mut k = 0;
        while k < n {
            data[off + k] ^= ks[k];
            k += 1;
        }
        off += n;
        ctr += 1;
    }
}

pub fn gcm_tag(key: &[u8; 16], iv: &[u8; 12], aad: &[u8], data: &[u8]) -> [u8; 16] {
    let aes = Aes::new(key);
    let hb = aes.block(&[0u8; 16]);
    let mut h = [0u64; 2];
    let mut i = 0;
    while i < 8 {
        h[0] = (h[0] << 8) | hb[i] as u64;
        h[1] = (h[1] << 8) | hb[i + 8] as u64;
        i += 1;
    }
    let mut j0 = [0u8; 16];
    j0[..12].copy_from_slice(iv);
    j0[15] = 1;
    let y = aes.block(&j0);
    let mut acc = [0u64; 2];
    let mut put = |acc: &mut [u64; 2], blk: &[u8]| {
        let mut t = [0u64; 2];
        let mut i = 0;
        while i < 8 {
            t[0] = (t[0] << 8) | blk[i] as u64;
            t[1] = (t[1] << 8) | blk[i + 8] as u64;
            i += 1;
        }
        acc[0] ^= t[0];
        acc[1] ^= t[1];
        ghash_mul(acc, &h);
    };
    let mut i = 0;
    while i + 16 <= aad.len() {
        put(&mut acc, &aad[i..i + 16]);
        i += 16;
    }
    if i < aad.len() {
        let mut b = [0u8; 16];
        b[..aad.len() - i].copy_from_slice(&aad[i..]);
        put(&mut acc, &b);
    }
    let mut i = 0;
    while i + 16 <= data.len() {
        put(&mut acc, &data[i..i + 16]);
        i += 16;
    }
    if i < data.len() {
        let mut b = [0u8; 16];
        b[..data.len() - i].copy_from_slice(&data[i..]);
        put(&mut acc, &b);
    }
    let mut lens = [0u8; 16];
    let ab = (aad.len() as u64 * 8).to_be_bytes();
    let cb = (data.len() as u64 * 8).to_be_bytes();
    lens[..8].copy_from_slice(&ab);
    lens[8..].copy_from_slice(&cb);
    put(&mut acc, &lens);
    let mut tag = [0u8; 16];
    let mut i = 0;
    while i < 8 {
        tag[i] = (acc[0] >> (56 - i * 8)) as u8;
        tag[i + 8] = (acc[1] >> (56 - i * 8)) as u8;
        i += 1;
    }
    let mut i = 0;
    while i < 16 {
        tag[i] ^= y[i];
        i += 1;
    }
    tag
}

pub fn gcm_seal(key: &[u8; 16], iv: &[u8; 12], aad: &[u8], data: &mut [u8]) -> [u8; 16] {
    gcm_xor(key, iv, data);
    gcm_tag(key, iv, aad, data)
}

pub fn gcm_open(
    key: &[u8; 16],
    iv: &[u8; 12],
    aad: &[u8],
    data: &mut [u8],
    tag: &[u8; 16],
) -> bool {
    let t = gcm_tag(key, iv, aad, data);
    if &t != tag {
        return false;
    }
    gcm_xor(key, iv, data);
    true
}

type Fe = [u64; 5];

const MASK51: u64 = (1u64 << 51) - 1;

fn fe_from(b: &[u8; 32]) -> Fe {
    let mut r = [0u64; 5];
    let mut i = 0;
    while i < 5 {
        let start = i * 51;
        let mut v = 0u64;
        let mut k = 0;
        while k < 51 {
            let p = start + k;
            if p < 256 && (b[p / 8] >> (p % 8)) & 1 == 1 {
                v |= 1u64 << k;
            }
            k += 1;
        }
        r[i] = v;
        i += 1;
    }
    r
}

fn fe_reduce(mut r: Fe) -> Fe {
    let mut c = 0u64;
    let mut i = 0;
    while i < 4 {
        r[i] += c;
        c = r[i] >> 51;
        r[i] &= MASK51;
        i += 1;
    }
    r[4] += c;
    c = r[4] >> 51;
    r[4] &= MASK51;
    r[0] += c * 19;
    c = r[0] >> 51;
    r[0] &= MASK51;
    r[1] += c;
    r
}

fn fe_add(a: &Fe, b: &Fe) -> Fe {
    let mut r = [0u64; 5];
    let mut i = 0;
    while i < 5 {
        r[i] = a[i] + b[i];
        i += 1;
    }
    fe_reduce(r)
}

fn fe_sub(a: &Fe, b: &Fe) -> Fe {
    let mut r = [0u64; 5];
    let mut borrow = 0i64;
    let mut i = 0;
    while i < 5 {
        let d = a[i] as i64 - b[i] as i64 - borrow;
        if d < 0 {
            r[i] = (d + (1i64 << 51)) as u64;
            borrow = 1;
        } else {
            r[i] = d as u64;
            borrow = 0;
        }
        i += 1;
    }
    if borrow != 0 {
        let mut bo = 19u64;
        let mut i = 0;
        while i < 5 && bo != 0 {
            let v = r[i].wrapping_sub(bo);
            bo = if r[i] < bo { 1 } else { 0 };
            r[i] = v & MASK51;
            i += 1;
        }
    }
    fe_reduce(r)
}

fn fe_mul(f: &Fe, g: &Fe) -> Fe {
    let f0 = f[0] as u128;
    let f1 = f[1] as u128;
    let f2 = f[2] as u128;
    let f3 = f[3] as u128;
    let f4 = f[4] as u128;
    let g0 = g[0] as u128;
    let g1 = g[1] as u128;
    let g2 = g[2] as u128;
    let g3 = g[3] as u128;
    let g4 = g[4] as u128;
    let g1_19 = 19 * g1;
    let g2_19 = 19 * g2;
    let g3_19 = 19 * g3;
    let g4_19 = 19 * g4;
    let h0 = f0 * g0 + f1 * g4_19 + f2 * g3_19 + f3 * g2_19 + f4 * g1_19;
    let mut h1 = f0 * g1 + f1 * g0 + f2 * g4_19 + f3 * g3_19 + f4 * g2_19;
    let mut h2 = f0 * g2 + f1 * g1 + f2 * g0 + f3 * g4_19 + f4 * g3_19;
    let mut h3 = f0 * g3 + f1 * g2 + f2 * g1 + f3 * g0 + f4 * g4_19;
    let mut h4 = f0 * g4 + f1 * g3 + f2 * g2 + f3 * g1 + f4 * g0;
    let mut r = [0u64; 5];
    let mut c: u128;
    c = h0 >> 51;
    r[0] = (h0 as u64) & MASK51;
    h1 += c;
    c = h1 >> 51;
    r[1] = (h1 as u64) & MASK51;
    h2 += c;
    c = h2 >> 51;
    r[2] = (h2 as u64) & MASK51;
    h3 += c;
    c = h3 >> 51;
    r[3] = (h3 as u64) & MASK51;
    h4 += c;
    c = h4 >> 51;
    r[4] = (h4 as u64) & MASK51;
    r[0] += (c as u64) * 19;
    let c2 = r[0] >> 51;
    r[0] &= MASK51;
    r[1] += c2;
    r
}

fn fe_sq(a: &Fe) -> Fe {
    fe_mul(a, a)
}

fn fe_mul121665(a: &Fe) -> Fe {
    let mut r = [0u64; 5];
    let mut c: u128 = 0;
    let mut i = 0;
    while i < 5 {
        let t = (a[i] as u128) * 121665 + c;
        r[i] = (t as u64) & MASK51;
        c = t >> 51;
        i += 1;
    }
    r[0] += (c as u64) * 19;
    let c2 = r[0] >> 51;
    r[0] &= MASK51;
    r[1] += c2;
    fe_reduce(r)
}

fn fe_pow(a: &Fe, e: &[u8; 32]) -> Fe {
    let mut r: Fe = [1, 0, 0, 0, 0];
    let mut i = 255i32;
    while i >= 0 {
        r = fe_sq(&r);
        let byte = e[(i / 8) as usize];
        if (byte >> (i % 8)) & 1 == 1 {
            r = fe_mul(&r, a);
        }
        i -= 1;
    }
    r
}

fn fe_invert(a: &Fe) -> Fe {
    let mut e = [0xFFu8; 32];
    e[0] = 0xEB;
    e[31] = 0x7F;
    let mut e2 = e;
    e2[0] = 0xEB;
    fe_pow(a, &e2)
}

fn fe_cswap(a: &mut Fe, b: &mut Fe, sw: u64) {
    let m = 0u64.wrapping_sub(sw);
    let mut i = 0;
    while i < 5 {
        let t = m & (a[i] ^ b[i]);
        a[i] ^= t;
        b[i] ^= t;
        i += 1;
    }
}

fn fe_to_bytes(a: &Fe) -> [u8; 32] {
    let mut r = fe_reduce(*a);
    let mut c = 0u64;
    let mut i = 0;
    while i < 4 {
        r[i] += c;
        c = r[i] >> 51;
        r[i] &= MASK51;
        i += 1;
    }
    r[4] += c;
    c = r[4] >> 51;
    r[4] &= MASK51;
    r[0] += c * 19;
    let c2 = r[0] >> 51;
    r[0] &= MASK51;
    r[1] += c2;
    let p = [(1u64 << 51) - 19, MASK51, MASK51, MASK51, MASK51];
    let mut t = [0u64; 5];
    let mut borrow = 0i128;
    let mut i = 0;
    while i < 5 {
        let d = r[i] as i128 - p[i] as i128 - borrow;
        if d < 0 {
            t[i] = (d + (1i128 << 51)) as u64;
            borrow = 1;
        } else {
            t[i] = d as u64;
            borrow = 0;
        }
        i += 1;
    }
    if borrow == 0 {
        r = t;
    }
    let mut out = [0u8; 32];
    let mut i = 0;
    while i < 5 {
        let v = r[i];
        let mut k = 0;
        while k < 51 {
            if (v >> k) & 1 == 1 {
                let p2 = i * 51 + k;
                if p2 < 256 {
                    out[p2 / 8] |= 1 << (p2 % 8);
                }
            }
            k += 1;
        }
        i += 1;
    }
    out
}

pub fn x25519(scalar: &[u8; 32], point: &[u8; 32]) -> [u8; 32] {
    let mut k = *scalar;
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
    let mut x1b = *point;
    x1b[31] &= 127;
    let x1 = fe_from(&x1b);
    let mut x2: Fe = [1, 0, 0, 0, 0];
    let mut z2: Fe = [0; 5];
    let mut x3 = x1;
    let mut z3: Fe = [1, 0, 0, 0, 0];
    let mut swap = 0u64;
    let mut i = 254i32;
    while i >= 0 {
        let b = ((k[(i / 8) as usize] >> (i % 8)) & 1) as u64;
        swap ^= b;
        fe_cswap(&mut x2, &mut x3, swap);
        fe_cswap(&mut z2, &mut z3, swap);
        swap = b;
        let a = fe_add(&x2, &z2);
        let aa = fe_sq(&a);
        let b2 = fe_sub(&x2, &z2);
        let bb = fe_sq(&b2);
        let e = fe_sub(&aa, &bb);
        let c = fe_add(&x3, &z3);
        let d = fe_sub(&x3, &z3);
        let da = fe_mul(&d, &a);
        let cb = fe_mul(&c, &b2);
        let t1 = fe_add(&da, &cb);
        x3 = fe_sq(&t1);
        let t2 = fe_sub(&da, &cb);
        let t2sq = fe_sq(&t2);
        z3 = fe_mul(&x1, &t2sq);
        x2 = fe_mul(&aa, &bb);
        let m = fe_mul121665(&e);
        z2 = fe_mul(&e, &fe_add(&aa, &m));
        i -= 1;
    }
    fe_cswap(&mut x2, &mut x3, swap);
    fe_cswap(&mut z2, &mut z3, swap);
    let zi = fe_invert(&z2);
    fe_to_bytes(&fe_mul(&x2, &zi))
}

fn hex(b: &[u8]) {
    let mut i = 0;
    while i < b.len() {
        sloghex(b[i] as u64);
        i += 1;
    }
    slog("\n");
}

fn cmp(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

fn hx(s: &str, out: &mut [u8]) {
    let b = s.as_bytes();
    let mut i = 0;
    while i * 2 + 1 < b.len() && i < out.len() {
        let hi = if b[i * 2] <= b'9' {
            b[i * 2] - b'0'
        } else {
            b[i * 2] - b'a' + 10
        };
        let lo = if b[i * 2 + 1] <= b'9' {
            b[i * 2 + 1] - b'0'
        } else {
            b[i * 2 + 1] - b'a' + 10
        };
        out[i] = (hi << 4) | lo;
        i += 1;
    }
}

pub fn selftest() {
    let d = sha256(b"abc");
    let mut e = [0u8; 32];
    hx("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", &mut e);
    slog("[crypto] sha256 ");
    slog(if cmp(&d, &e) { "PASS\n" } else { "FAIL\n" });
    if !cmp(&d, &e) {
        hex(&d);
    }

    let mut key = [0u8; 20];
    let mut i = 0;
    while i < 20 {
        key[i] = 0x0b;
        i += 1;
    }
    let m = hmac(&key, b"Hi There");
    hx("b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7", &mut e);
    slog("[crypto] hmac   ");
    slog(if cmp(&m, &e) { "PASS\n" } else { "FAIL\n" });

    let mut k16 = [0u8; 16];
    let mut i = 0;
    while i < 16 {
        k16[i] = i as u8;
        i += 1;
    }
    let mut blk = [0u8; 16];
    hx("00112233445566778899aabbccddeeff", &mut blk);
    let ct = Aes::new(&k16).block(&blk);
    hx("69c4e0d86a7b0430d8cdb78070b4c55a", &mut e);
    slog("[crypto] aes128 ");
    slog(if cmp(&ct, &e[..16]) { "PASS\n" } else { "FAIL\n" });
    if !cmp(&ct, &e[..16]) {
        hex(&ct);
    }

    let zk = [0u8; 16];
    let ziv = [0u8; 12];
    let mut empty: [u8; 0] = [];
    let tag = gcm_seal(&zk, &ziv, &[], &mut empty);
    hx("58e2fccefa7e3061367f1d57a4e7455a", &mut e);
    slog("[crypto] gcm    ");
    slog(if cmp(&tag, &e[..16]) { "PASS\n" } else { "FAIL\n" });
    if !cmp(&tag, &e[..16]) {
        hex(&tag);
    }

    let mut sc = [0u8; 32];
    let mut pt = [0u8; 32];
    hx("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4", &mut sc);
    hx("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c", &mut pt);
    let s = x25519(&sc, &pt);
    hx("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552", &mut e);
    slog("[crypto] x25519 ");
    slog(if cmp(&s, &e) { "PASS\n" } else { "FAIL\n" });
    if !cmp(&s, &e) {
        hex(&s);
    }

    {
        let mut t2 = [0u8; 32];
        t2[0] = 2;
        let mut t3 = [0u8; 32];
        t3[0] = 3;
        let mut prod = fe_to_bytes(&fe_mul(&fe_from(&t2), &fe_from(&t3)));
        let mut want = [0u8; 32];
        want[0] = 6;
        slog("[crypto] femul  ");
        slog(if cmp(&prod, &want) { "PASS\n" } else { "FAIL\n" });
        let mut q = [0u8; 32];
        q[0] = 7;
        let fq = fe_from(&q);
        let inv = fe_invert(&fq);
        let one = fe_to_bytes(&fe_mul(&fq, &inv));
        let mut w1 = [0u8; 32];
        w1[0] = 1;
        slog("[crypto] feinv  ");
        slog(if cmp(&one, &w1) { "PASS\n" } else { "FAIL\n" });
    }
    let mut a1 = [0u8; 32];
    let mut b1 = [0u8; 32];
    hx("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a", &mut a1);
    let base: [u8; 32] = {
        let mut t = [0u8; 32];
        t[0] = 9;
        t
    };
    let p1 = x25519(&a1, &base);
    hx("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a", &mut e);
    slog("[crypto] x25519b ");
    slog(if cmp(&p1, &e) { "PASS\n" } else { "FAIL\n" });
    if !cmp(&p1, &e) {
        hex(&p1);
    }
    b1[0] = 0;
    let _ = b1;
}
