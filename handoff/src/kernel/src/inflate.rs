// wfOS x64 · DEFLATE 解压（PNG / DOCX 共用）· WenFan_wfcc
const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

struct Bits<'a> {
    d: &'a [u8],
    i: usize,
    b: u32,
    n: u32,
}

impl<'a> Bits<'a> {
    fn get(&mut self, k: u32) -> Option<u32> {
        while self.n < k {
            if self.i >= self.d.len() {
                return None;
            }
            self.b |= (self.d[self.i] as u32) << self.n;
            self.i += 1;
            self.n += 8;
        }
        let v = self.b & ((1u32 << k) - 1);
        self.b >>= k;
        self.n -= k;
        Some(v)
    }
    fn align(&mut self) {
        self.b = 0;
        self.n = 0;
    }
}

struct Huff {
    cnt: [u16; 16],
    sym: [u16; 288],
}

impl Huff {
    fn build(lens: &[u8]) -> Huff {
        let mut h = Huff { cnt: [0; 16], sym: [0; 288] };
        let mut i = 0;
        while i < lens.len() {
            h.cnt[lens[i] as usize] += 1;
            i += 1;
        }
        let mut off = [0u16; 16];
        let mut sum = 0;
        let mut l = 1;
        while l < 16 {
            off[l] = sum;
            sum += h.cnt[l];
            l += 1;
        }
        let mut i = 0;
        while i < lens.len() {
            let l = lens[i] as usize;
            if l != 0 {
                h.sym[off[l] as usize] = i as u16;
                off[l] += 1;
            }
            i += 1;
        }
        h.cnt[0] = 0;
        h
    }
    fn dec(&self, b: &mut Bits) -> Option<u16> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut idx = 0i32;
        let mut len = 1;
        while len < 16 {
            code |= b.get(1)? as i32;
            let c = self.cnt[len] as i32;
            if code - first < c {
                return Some(self.sym[(idx + code - first) as usize]);
            }
            idx += c;
            first = (first + c) << 1;
            code <<= 1;
            len += 1;
        }
        None
    }
}

pub fn zlib(src: &[u8], dst: &mut [u8]) -> Option<usize> {
    if src.len() < 2 {
        return None;
    }
    raw(&src[2..], dst)
}

pub fn raw(src: &[u8], dst: &mut [u8]) -> Option<usize> {
    let mut b = Bits { d: src, i: 0, b: 0, n: 0 };
    let mut o = 0usize;
    loop {
        let last = b.get(1)?;
        let ty = b.get(2)?;
        if ty == 0 {
            b.align();
            if b.i + 4 > src.len() {
                return None;
            }
            let n = src[b.i] as usize | (src[b.i + 1] as usize) << 8;
            b.i += 4;
            if b.i + n > src.len() || o + n > dst.len() {
                return None;
            }
            dst[o..o + n].copy_from_slice(&src[b.i..b.i + n]);
            b.i += n;
            o += n;
        } else if ty == 1 {
            let mut ll = [0u8; 288];
            let mut i = 0;
            while i < 288 {
                ll[i] = if i < 144 { 8 } else if i < 256 { 9 } else if i < 280 { 7 } else { 8 };
                i += 1;
            }
            let lt = Huff::build(&ll);
            let dl = [5u8; 30];
            let dt = Huff::build(&dl);
            o = block(&mut b, &lt, &dt, dst, o)?;
        } else if ty == 2 {
            let hlit = b.get(5)? as usize + 257;
            let hdist = b.get(5)? as usize + 1;
            let hclen = b.get(4)? as usize + 4;
            let ord = [16usize, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
            let mut cl = [0u8; 19];
            let mut i = 0;
            while i < hclen {
                cl[ord[i]] = b.get(3)? as u8;
                i += 1;
            }
            let ct = Huff::build(&cl);
            let mut lens = [0u8; 320];
            let mut n = 0;
            while n < hlit + hdist {
                let s = ct.dec(&mut b)?;
                if s < 16 {
                    lens[n] = s as u8;
                    n += 1;
                } else {
                    let (rep, val) = match s {
                        16 => {
                            if n == 0 {
                                return None;
                            }
                            (3 + b.get(2)? as usize, lens[n - 1])
                        }
                        17 => (3 + b.get(3)? as usize, 0),
                        _ => (11 + b.get(7)? as usize, 0),
                    };
                    if n + rep > hlit + hdist {
                        return None;
                    }
                    let mut k = 0;
                    while k < rep {
                        lens[n] = val;
                        n += 1;
                        k += 1;
                    }
                }
            }
            let lt = Huff::build(&lens[..hlit]);
            let dt = Huff::build(&lens[hlit..hlit + hdist]);
            o = block(&mut b, &lt, &dt, dst, o)?;
        } else {
            return None;
        }
        if last == 1 {
            return Some(o);
        }
    }
}

fn block(b: &mut Bits, lt: &Huff, dt: &Huff, dst: &mut [u8], mut o: usize) -> Option<usize> {
    loop {
        let s = lt.dec(b)? as usize;
        if s < 256 {
            if o >= dst.len() {
                return None;
            }
            dst[o] = s as u8;
            o += 1;
        } else if s == 256 {
            return Some(o);
        } else {
            let i = s - 257;
            if i >= 29 {
                return None;
            }
            let len = LBASE[i] as usize + b.get(LEXT[i] as u32)? as usize;
            let ds = dt.dec(b)? as usize;
            if ds >= 30 {
                return None;
            }
            let d = DBASE[ds] as usize + b.get(DEXT[ds] as u32)? as usize;
            if d > o || o + len > dst.len() {
                return None;
            }
            let mut k = 0;
            while k < len {
                dst[o] = dst[o - d];
                o += 1;
                k += 1;
            }
        }
    }
}
