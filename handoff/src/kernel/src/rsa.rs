// wfOS x64 · RSA PKCS#1 v1.5 / SHA-256 验签（蒙哥马利模幂）· WenFan_wfcc
use crate::crypto::sha256;

const MAXK: usize = 64;

fn be_limbs(b: &[u8], out: &mut [u64; MAXK]) -> usize {
    let mut i = 0;
    let mut pos = b.len();
    while pos > 0 {
        let take = if pos >= 8 { 8 } else { pos };
        let mut v = 0u64;
        let mut k = 0;
        while k < take {
            v |= (b[pos - 1 - k] as u64) << (8 * k);
            k += 1;
        }
        out[i] = v;
        i += 1;
        pos -= take;
    }
    while i > 0 && out[i - 1] == 0 {
        i -= 1;
    }
    i
}

fn ge(a: &[u64; MAXK], b: &[u64; MAXK], k: usize) -> bool {
    let mut i = k;
    while i > 0 {
        i -= 1;
        if a[i] != b[i] {
            return a[i] > b[i];
        }
    }
    true
}

fn sub(a: &mut [u64; MAXK], b: &[u64; MAXK], k: usize) {
    let mut borrow = 0u64;
    let mut i = 0;
    while i < k {
        let (d, b1) = a[i].overflowing_sub(b[i]);
        let (d2, b2) = d.overflowing_sub(borrow);
        a[i] = d2;
        borrow = (b1 as u64) | (b2 as u64);
        i += 1;
    }
}

fn mont_mul(a: &[u64; MAXK], b: &[u64; MAXK], n: &[u64; MAXK], k: usize, n0: u64) -> [u64; MAXK] {
    let mut t = [0u64; MAXK + 1];
    let mut i = 0;
    while i < k {
        let ai = a[i] as u128;
        let mut carry = 0u128;
        let mut j = 0;
        while j < k {
            let p = ai * b[j] as u128 + t[j] as u128 + carry;
            t[j] = p as u64;
            carry = p >> 64;
            j += 1;
        }
        let s = t[k] as u128 + carry;
        t[k] = s as u64;
        t[k + 1] = (s >> 64) as u64;
        let m = t[0].wrapping_mul(n0);
        let mut carry = 0u128;
        let mut j = 0;
        while j < k {
            let p = m as u128 * n[j] as u128 + t[j] as u128 + carry;
            t[j] = p as u64;
            carry = p >> 64;
            j += 1;
        }
        let s = t[k] as u128 + carry;
        t[k] = s as u64;
        t[k + 1] += (s >> 64) as u64;
        j = 0;
        while j < k {
            t[j] = t[j + 1];
            j += 1;
        }
        t[k] = t[k + 1];
        t[k + 1] = 0;
        i += 1;
    }
    let mut r = [0u64; MAXK];
    let mut i = 0;
    while i < k {
        r[i] = t[i];
        i += 1;
    }
    if t[k] != 0 || ge(&r, n, k) {
        sub(&mut r, n, k);
    }
    r
}

fn n0inv(n: &[u64; MAXK]) -> u64 {
    let mut x = 1u64;
    let n0 = n[0];
    let mut i = 0;
    while i < 8 {
        x = x.wrapping_mul(2u64.wrapping_sub(n0.wrapping_mul(x)));
        i += 1;
    }
    0u64.wrapping_sub(x)
}

fn modexp(base: &[u8], exp: &[u8], n: &[u8], k: usize) -> Option<[u8; 512]> {
    let mut nl = [0u64; MAXK];
    let mut bl = [0u64; MAXK];
    let mut el = [0u64; MAXK];
    be_limbs(n, &mut nl);
    be_limbs(base, &mut bl);
    let ek = be_limbs(exp, &mut el);
    if k == 0 || k > MAXK {
        return None;
    }
    let n0 = n0inv(&nl);
    let mut r2 = [0u64; MAXK];
    r2[0] = 1;
    let mut i = 0;
    while i < 2 * k * 64 {
        let mut carry = 0u64;
        let mut j = 0;
        while j < k {
            let v = (r2[j] << 1) | carry;
            carry = r2[j] >> 63;
            r2[j] = v;
            j += 1;
        }
        if carry != 0 || ge(&r2, &nl, k) {
            sub(&mut r2, &nl, k);
        }
        i += 1;
    }
    let one = {
        let mut o = [0u64; MAXK];
        o[0] = 1;
        o
    };
    let r2m = mont_mul(&r2, &one, &nl, k, n0);
    let mut bm = mont_mul(&bl, &r2, &nl, k, n0);
    let mut rm = mont_mul(&one, &r2, &nl, k, n0);
    let bits = ek * 64;
    let mut i = bits;
    while i > 0 {
        i -= 1;
        rm = mont_mul(&rm, &rm, &nl, k, n0);
        if (el[i / 64] >> (i % 64)) & 1 == 1 {
            rm = mont_mul(&rm, &bm, &nl, k, n0);
        }
    }
    rm = mont_mul(&rm, &one, &nl, k, n0);
    let _ = bm;
    let mut out = [0u8; 512];
    let mut i = 0;
    while i < k {
        let v = rm[i];
        let mut j = 0;
        while j < 8 {
            out[512 - (i * 8 + j) - 1] = (v >> (j * 8)) as u8;
            j += 1;
        }
        i += 1;
    }
    Some(out)
}

const DI_SHA256: [u8; 19] = [
    0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05,
    0x00, 0x04, 0x20,
];

pub fn verify(n: &[u8], e: &[u8], sig: &[u8], msg: &[u8]) -> bool {
    let k = (n.len() + 7) / 8;
    if k == 0 || k > MAXK || sig.len() > n.len() {
        return false;
    }
    let em = match modexp(sig, e, n, k) {
        Some(v) => v,
        None => return false,
    };
    let s = 512 - n.len();
    let b = &em[s..512];
    if b.len() < 2 || b[0] != 0 || b[1] != 1 {
        return false;
    }
    let mut i = 2;
    while i < b.len() && b[i] == 0xFF {
        i += 1;
    }
    if i >= b.len() || b[i] != 0 || i < 10 {
        return false;
    }
    let di = &b[i + 1..];
    if di.len() != DI_SHA256.len() + 32 {
        return false;
    }
    let mut j = 0;
    while j < DI_SHA256.len() {
        if di[j] != DI_SHA256[j] {
            return false;
        }
        j += 1;
    }
    let h = sha256(msg);
    j = 0;
    while j < 32 {
        if di[DI_SHA256.len() + j] != h[j] {
            return false;
        }
        j += 1;
    }
    true
}
