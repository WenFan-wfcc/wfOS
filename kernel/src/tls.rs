// wfOS x64 · TLS 1.2 客户端（ECDHE-RSA / AES-128-GCM-SHA256）与证书链校验 · WenFan_wfcc
use crate::crypto::{gcm_open, gcm_seal, hmac, prf, sha256, x25519};
use crate::roots::{ROOTS, ROOTHASH};
use crate::rsa;

fn tl(b: &[u8], i: usize) -> Option<(u8, usize, usize, usize)> {
    if i + 2 > b.len() {
        return None;
    }
    let tag = b[i];
    let mut p = i + 1;
    let first = b[p];
    p += 1;
    let l;
    if first & 0x80 == 0 {
        l = first as usize;
    } else {
        let n = (first & 0x7f) as usize;
        if n == 0 || n > 4 || p + n > b.len() {
            return None;
        }
        let mut v = 0usize;
        let mut k = 0;
        while k < n {
            v = (v << 8) | b[p + k] as usize;
            k += 1;
        }
        p += n;
        l = v;
    }
    if p + l > b.len() {
        return None;
    }
    Some((tag, i, p, l))
}

fn kids(b: &[u8], out: &mut [(u8, usize, usize, usize); 20]) -> usize {
    let mut n = 0;
    let mut pos = 0;
    while pos < b.len() && n < 20 {
        let t = match tl(b, pos) {
            Some(v) => v,
            None => break,
        };
        out[n] = t;
        n += 1;
        pos = t.2 + t.3;
    }
    n
}

pub struct Cert<'a> {
    pub der: &'a [u8],
    pub tbs: &'a [u8],
    pub sig: &'a [u8],
    pub n: &'a [u8],
    pub e: &'a [u8],
    pub ec: Option<(&'a [u8], &'a [u8])>,
    pub spki: &'a [u8],
}

fn parse_cert(der: &[u8]) -> Option<Cert<'_>> {
    let top = tl(der, 0)?;
    if top.0 != 0x30 {
        return None;
    }
    let body = &der[top.2..top.2 + top.3];
    let mut k = [(0u8, 0usize, 0usize, 0usize); 20];
    let nk = kids(body, &mut k);
    if nk < 3 || k[0].0 != 0x30 || k[2].0 != 0x03 || k[2].3 < 2 {
        return None;
    }
    let tbs = &body[k[0].1..k[0].2 + k[0].3];
    let sig = &body[k[2].2 + 1..k[2].2 + k[2].3];
    let tc = tl(tbs, 0)?;
    if tc.0 != 0x30 {
        return None;
    }
    let tcontent = &tbs[tc.2..tc.2 + tc.3];
    let mut j = [(0u8, 0usize, 0usize, 0usize); 20];
    let nj = kids(tcontent, &mut j);
    let mut spki = None;
    let mut spkif = None;
    let mut n = 0;
    while n < nj {
        if j[n].0 == 0x30 {
            let sub = &tcontent[j[n].2..j[n].2 + j[n].3];
            let mut m = [(0u8, 0usize, 0usize, 0usize); 20];
            let nm = kids(sub, &mut m);
            if nm >= 2 && m[0].0 == 0x30 && m[1].0 == 0x03 && m[1].3 > 2 {
                spki = Some(sub);
                spkif = Some(&tcontent[j[n].1..j[n].2 + j[n].3]);
                break;
            }
        }
        n += 1;
    }
    let spki = spki?;
    let spki = spki;
    let spkif = spkif?;
    let mut a = [(0u8, 0usize, 0usize, 0usize); 20];
    let na = kids(spki, &mut a);
    if na < 2 || a[1].0 != 0x03 || a[1].3 < 2 {
        return None;
    }
    let alg = &spki[a[0].2..a[0].2 + a[0].3];
    let mut a0 = [(0u8, 0usize, 0usize, 0usize); 20];
    let na0 = kids(alg, &mut a0);
    if na0 >= 1 && a0[0].0 == 0x06 {
        let oid = &alg[a0[0].2..a0[0].2 + a0[0].3];
        if oid == [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01] {
            let bits = &spki[a[1].2 + 1..a[1].2 + a[1].3];
            if bits.len() != 65 || bits[0] != 0x04 {
                return None;
            }
            return Some(Cert {
                der,
                tbs,
                sig,
                n: &[],
                e: &[],
                ec: Some((&bits[1..33], &bits[33..65])),
                spki: spkif,
            });
        }
    }
    let keybits = &spki[a[1].2 + 1..a[1].2 + a[1].3];
    let kb = tl(keybits, 0)?;
    if kb.0 != 0x30 {
        return None;
    }
    let rsab = &keybits[kb.2..kb.2 + kb.3];
    let mut b2 = [(0u8, 0usize, 0usize, 0usize); 20];
    let nb = kids(rsab, &mut b2);
    if nb < 2 || b2[0].0 != 0x02 || b2[1].0 != 0x02 {
        return None;
    }
    let mut nmod = &rsab[b2[0].2..b2[0].2 + b2[0].3];
    if !nmod.is_empty() && nmod[0] == 0 {
        nmod = &nmod[1..];
    }
    let mut e = &rsab[b2[1].2..b2[1].2 + b2[1].3];
    if !e.is_empty() && e[0] == 0 {
        e = &e[1..];
    }
    Some(Cert { der, tbs, sig, n: nmod, e, ec: None, spki: spkif })
}

pub fn host_match(name: &[u8], host: &str) -> bool {
    let hb = host.as_bytes();
    if name.eq_ignore_ascii_case(hb) {
        return true;
    }
    if name.len() > 2 && name[0] == b'*' && name[1] == b'.' {
        let suf = &name[2..];
        if hb.len() > suf.len() + 1 && hb[hb.len() - suf.len()..].eq_ignore_ascii_case(suf) && hb[hb.len() - suf.len() - 1] == b'.' {
            let first = &hb[..hb.len() - suf.len() - 1];
            if !first.is_empty() && !first.contains(&b'.') {
                return true;
            }
        }
    }
    false
}

pub fn san_has(der: &[u8], host: &str) -> bool {
    let c = match parse_cert(der) {
        Some(v) => v,
        None => return false,
    };
    let tc = match tl(c.tbs, 0) {
        Some(v) => v,
        None => return false,
    };
    let tcontent = &c.tbs[tc.2..tc.2 + tc.3];
    let mut k = [(0u8, 0usize, 0usize, 0usize); 20];
    let n = kids(tcontent, &mut k);
    let mut ext = None;
    let mut i = 0;
    while i < n {
        if k[i].0 == 0xa3 {
            ext = Some(&tcontent[k[i].2..k[i].2 + k[i].3]);
        }
        i += 1;
    }
    let ext = match ext {
        Some(v) => v,
        None => return false,
    };
    let mut e1 = [(0u8, 0usize, 0usize, 0usize); 20];
    let ne = kids(ext, &mut e1);
    if ne < 1 || e1[0].0 != 0x30 {
        return false;
    }
    let list = &ext[e1[0].2..e1[0].2 + e1[0].3];
    let mut k2 = [(0u8, 0usize, 0usize, 0usize); 20];
    let n2 = kids(list, &mut k2);
    let mut i = 0;
    while i < n2 {
        if k2[i].0 == 0x30 {
            let item = &list[k2[i].2..k2[i].2 + k2[i].3];
            let mut k3 = [(0u8, 0usize, 0usize, 0usize); 20];
            let n3 = kids(item, &mut k3);
            if n3 >= 2
                && k3[0].0 == 0x06
                && &item[k3[0].2..k3[0].2 + k3[0].3] == &[0x55, 0x1d, 0x11]
            {
                let mut i3 = 1;
                while i3 < n3 {
                    if k3[i3].0 == 0x04 {
                        let names = &item[k3[i3].2..k3[i3].2 + k3[i3].3];
                        let gn = match tl(names, 0) {
                            Some(v) => v,
                            None => return false,
                        };
                        let names2 = &names[gn.2..gn.2 + gn.3];
                        let mut k4 = [(0u8, 0usize, 0usize, 0usize); 20];
                        let n4 = kids(names2, &mut k4);
                        let mut i4 = 0;
                        while i4 < n4 {
                            if k4[i4].0 == 0x82 {
                                let name = &names2[k4[i4].2..k4[i4].2 + k4[i4].3];
                                if host_match(name, host) {
                                    return true;
                                }
                            }
                            i4 += 1;
                        }
                    }
                    i3 += 1;
                }
            }
        }
        i += 1;
    }
    false
}

fn trusted(der: &[u8]) -> bool {
    for r in ROOTS.iter() {
        if r.len() == der.len() && *r == der {
            return true;
        }
    }
    false
}

pub fn verify_chain(certs: &[&[u8]], host: &str) -> bool {
    if certs.is_empty() {
        return false;
    }
    let leaf = match parse_cert(certs[0]) {
        Some(v) => v,
        None => return false,
    };
    if !san_has(certs[0], host) {
        return false;
    }
    let mut i = 0;
    while i < certs.len() {
        let cur = match parse_cert(certs[i]) {
            Some(v) => v,
            None => return false,
        };
        let (inn, ine) = if i + 1 < certs.len() {
            let v = match parse_cert(certs[i + 1]) {
                Some(v) => v,
                None => return false,
            };
            (v.n, v.e)
        } else {
            (cur.n, cur.e)
        };
        if !rsa::verify(inn, ine, cur.sig, cur.tbs) {
            return false;
        }
        i += 1;
    }
    trusted(certs[certs.len() - 1])
}

pub struct Hs {
    pub client_random: [u8; 32],
    pub server_random: [u8; 32],
    pub master: [u8; 48],
    pub ck: [u8; 16],
    pub sk: [u8; 16],
    pub civ: [u8; 4],
    pub siv: [u8; 4],
    pub seq_c: u64,
    pub seq_s: u64,
    pub hand: [u8; 4096],
    pub hlen: usize,
}

impl Hs {
    pub fn new(seed: &[u8; 32]) -> Hs {
        Hs {
            client_random: *seed,
            server_random: [0; 32],
            master: [0; 48],
            ck: [0; 16],
            sk: [0; 16],
            civ: [0; 4],
            siv: [0; 4],
            seq_c: 0,
            seq_s: 0,
            hand: [0; 4096],
            hlen: 0,
        }
    }

    pub fn add(&mut self, m: &[u8]) {
        let n = m.len().min(self.hand.len() - self.hlen);
        self.hand[self.hlen..self.hlen + n].copy_from_slice(&m[..n]);
        self.hlen += n;
    }

    fn keys(&mut self, shared: &[u8; 32]) {
        let mut seed = [0u8; 64];
        seed[..32].copy_from_slice(&self.client_random);
        seed[32..].copy_from_slice(&self.server_random);
        let mut ms = [0u8; 48];
        prf(shared, b"master secret", &seed, &mut ms);
        self.master = ms;
        let mut seed2 = [0u8; 64];
        seed2[..32].copy_from_slice(&self.server_random);
        seed2[32..].copy_from_slice(&self.client_random);
        let mut kb = [0u8; 40];
        prf(&ms, b"key expansion", &seed2, &mut kb);
        self.ck.copy_from_slice(&kb[0..16]);
        self.sk.copy_from_slice(&kb[16..32]);
        self.civ.copy_from_slice(&kb[32..36]);
        self.siv.copy_from_slice(&kb[36..40]);
    }

    fn finished(&self, server: bool) -> [u8; 12] {
        let h = sha256(&self.hand[..self.hlen]);
        let mut out = [0u8; 12];
        prf(
            &self.master,
            if server {
                b"server finished"
            } else {
                b"client finished"
            },
            &h,
            &mut out,
        );
        out
    }
}

pub fn aes_gcm_seal_rec(
    key: &[u8; 16],
    iv: &[u8; 4],
    seq: u64,
    typ: u8,
    payload: &mut [u8],
    len: usize,
) -> usize {
    let mut i = len;
    while i > 0 {
        i -= 1;
        payload[i + 8] = payload[i];
    }
    payload[..8].copy_from_slice(&seq.to_be_bytes());
    let mut nonce = [0u8; 12];
    nonce[..4].copy_from_slice(iv);
    nonce[4..].copy_from_slice(&payload[..8]);
    let mut aad = [0u8; 13];
    aad[..8].copy_from_slice(&seq.to_be_bytes());
    aad[8] = typ;
    aad[9] = 3;
    aad[10] = 3;
    aad[11] = ((len >> 8) & 0xff) as u8;
    aad[12] = (len & 0xff) as u8;
    let tag = gcm_seal(key, &nonce, &aad, &mut payload[8..8 + len]);
    payload[8 + len..8 + len + 16].copy_from_slice(&tag);
    len + 24
}

pub fn aes_gcm_open_rec(
    key: &[u8; 16],
    iv: &[u8; 4],
    seq: u64,
    typ: u8,
    rec: &[u8],
    out: &mut [u8],
) -> Option<usize> {
    if rec.len() < 24 {
        return None;
    }
    let bl = rec.len() - 24;
    let mut nonce = [0u8; 12];
    nonce[..4].copy_from_slice(iv);
    nonce[4..].copy_from_slice(&rec[..8]);
    let mut aad = [0u8; 13];
    aad[..8].copy_from_slice(&seq.to_be_bytes());
    aad[8] = typ;
    aad[9] = 3;
    aad[10] = 3;
    aad[11] = ((bl >> 8) & 0xff) as u8;
    aad[12] = (bl & 0xff) as u8;
    out[..bl].copy_from_slice(&rec[8..8 + bl]);
    let mut tag = [0u8; 16];
    tag.copy_from_slice(&rec[8 + bl..rec.len()]);
    if !gcm_open(key, &nonce, &aad, &mut out[..bl], &tag) {
        return None;
    }
    Some(bl)
}

pub fn selftest() {
    use crate::desktop::{slog, sloghex};
    let mut pass = true;

    let ok = rsa::verify(
        crate::tlsec::RSA_N,
        crate::tlsec::RSA_E,
        crate::tlsec::RSA_SIG,
        crate::tlsec::MSG,
    );
    slog("[tls] rsa    ");
    slog(if ok { "PASS\n" } else { "FAIL\n" });
    pass &= ok;

    let c = parse_cert(crate::tlsec::LEAF_DER);
    slog("[tls] cert   ");
    slog(if c.is_some() { "PASS\n" } else { "FAIL\n" });
    pass &= c.is_some();

    let san = san_has(crate::tlsec::LEAF_DER, "test.wfos.local")
        && host_match(b"*.mcwfcc.win", "pay.mcwfcc.win")
        && !host_match(b"*.mcwfcc.win", "mcwfcc.win")
        && !host_match(b"*.mcwfcc.win", "a.b.mcwfcc.win");
    let san_neg = san_has(crate::tlsec::LEAF_DER, "evil.example");
    slog("[tls] san    ");
    slog(if san && !san_neg { "PASS\n" } else { "FAIL\n" });
    pass &= san && !san_neg;

    let chain = verify_chain_self();
    slog("[tls] chain  ");
    slog(if chain { "PASS\n" } else { "FAIL\n" });
    pass &= chain;

    let mut hs = Hs::new(&[7u8; 32]);
    hs.server_random = [9u8; 32];
    let mut seed = [0u8; 64];
    seed[..32].copy_from_slice(&hs.client_random);
    seed[32..].copy_from_slice(&hs.server_random);
    hs.keys(&[3u8; 32]);
    let mut buf = [0u8; 64];
    let msg: &[u8] = b"GET / HTTP/1.1\r\n\r\n";
    let n0 = msg.len();
    buf[..n0].copy_from_slice(msg);
    let total = aes_gcm_seal_rec(&hs.ck, &hs.civ, 0, 23, &mut buf, n0);
    let mut opened = [0u8; 64];
    let ok = aes_gcm_open_rec(&hs.ck, &hs.civ, 0, 23, &buf[..total], &mut opened) == Some(n0);
    slog("[tls] record ");
    slog(if ok && &opened[..3] == b"GET" { "PASS\n" } else { "FAIL\n" });
    pass &= ok;

    if !pass {
        sloghex(0);
    }
}

fn verify_chain_self() -> bool {
    let leaf = crate::tlsec::LEAF_DER;
    let root = crate::tlsec::ROOT_DER;
    let lc = match parse_cert(leaf) {
        Some(v) => v,
        None => return false,
    };
    let rc = match parse_cert(root) {
        Some(v) => v,
        None => return false,
    };
    rsa::verify(rc.n, rc.e, lc.sig, lc.tbs)
}

pub fn cert_of(der: &[u8]) -> Option<Cert<'_>> {
    parse_cert(der)
}

pub fn root_ok(der: &[u8]) -> bool {
    if trusted(der) {
        return true;
    }
    match parse_cert(der) {
        Some(c) => {
            let h = sha256(c.spki);
            ROOTHASH.iter().any(|r| *r == h)
        }
        None => false,
    }
}

pub fn probe() -> u8 {
    let _ = hmac(&[0u8; 32], b"x");
    let _ = x25519(&[1u8; 32], &[9u8; 32]);
    0
}
