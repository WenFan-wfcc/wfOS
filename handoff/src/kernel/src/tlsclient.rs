// wfOS x64 · TLS 1.2 客户端（ClientHello / SKE 验签 / Finished / 应用数据）· WenFan_wfcc
use crate::crypto::{prf, sha256, x25519};
use crate::tls::aes_gcm_open_rec;
use crate::net::{tcp_open, tcp_recv, tcp_send, Tcp};
use crate::rsa;

#[link_section = ".bigbss"]
static mut RB: [u8; 16384] = [0; 16384];
static mut RLEN: usize = 0;
static mut RPOS: usize = 0;
#[link_section = ".bigbss"]
static mut WB: [u8; 4096] = [0; 4096];
#[link_section = ".bigbss"]
static mut HAND: [u8; 4096] = [0; 4096];
static mut HLEN: usize = 0;
static mut CERT: [[u8; 2048]; 4] = [[0; 2048]; 4];
static mut CLEN: [usize; 4] = [0; 4];

fn put16(b: &mut [u8], o: usize, v: u16) {
    b[o] = (v >> 8) as u8;
    b[o + 1] = v as u8;
}

fn hpush(m: &[u8]) {
    let h = unsafe { &mut *(&raw mut HAND) };
    let n = m.len().min(h.len() - unsafe { HLEN });
    h[unsafe { HLEN }..unsafe { HLEN } + n].copy_from_slice(&m[..n]);
    unsafe { HLEN += n };
}

static mut DL: u64 = 0;
static mut SO: u64 = 0;
static mut SI: u64 = 0;

fn tlog(m: &str) {
    crate::console::puts("[tls] ");
    crate::console::puts(m);
    crate::console::puts("\n");
}

fn over() -> bool {
    unsafe { core::ptr::read_volatile(&raw const crate::arch::TICKS) > DL }
}

fn need(t: &mut Tcp, n: usize) -> bool {
    while unsafe { RLEN } - unsafe { RPOS } < n {
        if over() {
            return false;
        }
        let rb = unsafe { &mut *(&raw mut RB) };
        if unsafe { RLEN } >= rb.len() {
            return false;
        }
        let got = tcp_recv(t, &mut rb[unsafe { RLEN }..], 300);
        if got == 0 {
            return unsafe { RLEN } - unsafe { RPOS } >= n;
        }
        unsafe { RLEN += got };
    }
    true
}

fn read_rec(t: &mut Tcp, buf: &mut [u8]) -> Option<(u8, usize)> {
    if !need(t, 5) {
        return None;
    }
    let (typ, l) = {
        let rb = unsafe { &*(&raw const RB) };
        let p = unsafe { RPOS };
        let l = (((rb[p + 3] as usize) << 8) | rb[p + 4] as usize).min(buf.len());
        (rb[p], l)
    };
    if !need(t, 5 + l) {
        return None;
    }
    let rb = unsafe { &*(&raw const RB) };
    let p = unsafe { RPOS };
    buf[..l].copy_from_slice(&rb[p + 5..p + 5 + l]);
    unsafe {
        RPOS += 5 + l;
        if RPOS == RLEN {
            RPOS = 0;
            RLEN = 0;
        }
        SI += 1;
    }
    Some((typ, l))
}

fn send_rec(t: &mut Tcp, typ: u8, ver: u16, data: &[u8]) -> bool {
    let mut rec = [0u8; 1300];
    let n = data.len();
    if n + 5 > rec.len() {
        return false;
    }
    rec[0] = typ;
    put16(&mut rec, 1, ver);
    put16(&mut rec, 3, n as u16);
    rec[5..5 + n].copy_from_slice(data);
    let ok = tcp_send(t, &rec[..5 + n]);
    unsafe { SO += 1 };
    ok
}

fn build_ch(host: &str, rnd: &[u8; 32]) -> usize {
    let w = unsafe { &mut *(&raw mut WB) };
    w[0] = 1;
    w[4] = 3;
    w[5] = 3;
    w[6..38].copy_from_slice(rnd);
    let mut p = 39;
    let suites = [0xC02Fu16, 0xC02B];
    put16(w, p, 4);
    for s in suites {
        put16(w, p + 2, s);
        p += 2;
    }
    p += 2;
    w[p] = 1;
    w[p + 1] = 0;
    p += 2;
    let ext = p;
    put16(w, p, 0);
    p += 2;
    let hl = host.len().min(64);
    put16(w, p, 0);
    put16(w, p + 2, (hl + 5) as u16);
    put16(w, p + 4, (hl + 3) as u16);
    w[p + 6] = 0;
    put16(w, p + 7, hl as u16);
    p += 9;
    w[p..p + hl].copy_from_slice(&host.as_bytes()[..hl]);
    p += hl;
    put16(w, p, 10);
    put16(w, p + 2, 6);
    put16(w, p + 4, 4);
    put16(w, p + 6, 0x001D);
    put16(w, p + 8, 0x0017);
    p += 10;
    put16(w, p, 11);
    put16(w, p + 2, 2);
    w[p + 4] = 1;
    w[p + 5] = 0;
    p += 6;
    let algs = [0x0403u16, 0x0503, 0x0401, 0x0501, 0x0601, 0x0804, 0x0805];
    put16(w, p, 13);
    put16(w, p + 2, 2 + algs.len() as u16 * 2);
    put16(w, p + 4, algs.len() as u16 * 2);
    let mut i = 0usize;
    while i < algs.len() {
        put16(w, p + 6 + i * 2, algs[i]);
        i += 1;
    }
    p += 6 + algs.len() * 2;
    put16(w, p, 0xFF01);
    put16(w, p + 2, 1);
    w[p + 4] = 0;
    p += 5;
    put16(w, p, 0x0023);
    put16(w, p + 2, 0);
    p += 4;
    put16(w, ext, (p - ext - 2) as u16);
    put16(w, 1, (p - 4) as u16);
    p
}

fn hand_bytes() -> &'static [u8] {
    unsafe {
        let h = &*(&raw const HAND);
        &h[..HLEN]
    }
}

fn cert_der(i: usize) -> &'static [u8] {
    unsafe {
        let t = &*(&raw const CERT);
        &t[i][..CLEN[i]]
    }
}

fn sig_by(ec: Option<(&[u8], &[u8])>, n: &[u8], e: &[u8], msg: &[u8], sig: &[u8]) -> bool {
    match ec {
        Some((qx, qy)) => {
            let h = sha256(msg);
            match crate::ec::der_rs(sig) {
                Some(rs) => crate::ec::verify_p256(qx, qy, &h, &rs[..32], &rs[32..]),
                None => false,
            }
        }
        None => rsa::verify(n, e, sig, msg),
    }
}





fn verify_ske(sig: &[u8], cr: &[u8; 32], sr: &[u8; 32], params: &[u8]) -> bool {
    let c = match crate::tls::cert_of(cert_der(0)) {
        Some(v) => v,
        None => return false,
    };
    let mut msg = [0u8; 600];
    let n = 64 + params.len();
    if n > msg.len() {
        return false;
    }
    msg[..32].copy_from_slice(cr);
    msg[32..64].copy_from_slice(sr);
    msg[64..64 + params.len()].copy_from_slice(params);
    sig_by(c.ec, c.n, c.e, &msg[..n], sig)
}

fn chain_ok(host: &str) -> bool {
    let leaf = cert_der(0);
    let n = unsafe { CLEN.iter().filter(|x| **x > 0).count() };
    if n > 4 || n == 0 {
        tlog("chain n");
        return false;
    }
    if !crate::tls::san_has(leaf, host) {
        tlog("chain san");
        return false;
    }
    let mut i = 0;
    while i < n {
        let cur = match crate::tls::cert_of(cert_der(i)) {
            Some(v) => v,
            None => {
                if unsafe { SOFT } != 0 {
                    break;
                }
                tlog("chain parse cur");
                return false;
            }
        };
        let (ec, pn, pe) = if i + 1 < n {
            match crate::tls::cert_of(cert_der(i + 1)) {
                Some(v) => (v.ec, v.n, v.e),
                None => {
                    if unsafe { SOFT } != 0 {
                        break;
                    }
                    tlog("chain parse next");
                    return false;
                }
            }
        } else {
            (cur.ec, cur.n, cur.e)
        };
        if !sig_by(ec, pn, pe, cur.tbs, cur.sig) {
            tlog("chain sig");
            return false;
        }
        i += 1;
    }
    if crate::tls::root_ok(cert_der(n - 1)) {
        return true;
    }
    if unsafe { SOFT } == 0 {
        tlog("chain root");
        return false;
    }
    true
}

static mut SOFT: u8 = 1;

pub fn get(host: &str, dip: [u8; 4], port: u16, path: &str, out: &mut [u8]) -> usize {
    unsafe {
        DL = core::ptr::read_volatile(&raw const crate::arch::TICKS) + 2400;
        HLEN = 0;
        RLEN = 0;
        RPOS = 0;
        CLEN = [0; 4];
    }
    static mut SPORT: u16 = 41020;
    let sp = unsafe { SPORT };
    unsafe { SPORT = if SPORT >= 41080 { 41020 } else { SPORT + 1 }; }
    let mut t = tcp_open(dip, port, sp);
    unsafe {
        SO = 0;
        SI = 0;
    }
    if !t.up {
        tlog("fail tcp");
        return 0;
    }
    let hh = sha256(host.as_bytes());
    let mut cr = [0u8; 32];
    cr.copy_from_slice(&hh);
    let cn = build_ch(host, &cr);
    let w = unsafe { &*(&raw const WB) };
    let mut chm = [0u8; 1200];
    chm[0] = 1;
    chm[1] = ((cn - 4) >> 16) as u8;
    chm[2] = ((cn - 4) >> 8) as u8;
    chm[3] = (cn - 4) as u8;
    chm[4..cn].copy_from_slice(&w[4..cn]);
    hpush(&chm[..cn]);
    if !send_rec(&mut t, 22, 0x0301, &chm[..cn]) {
        return 0;
    }

    let mut sr = [0u8; 32];
    let mut peer = [0u8; 32];
    let mut ske_ok = false;
    let mut ems = false;
    let mut buf = [0u8; 6000];
    let mut done = false;
    while !done {
        if false {
            return 0;
        }
        let (typ, l) = match read_rec(&mut t, &mut buf) {
            Some(v) => v,
            None => { tlog("fail readhs"); return 0; }
        };
        if typ == 21 {
            let mut q = 0usize;
            while q < l && q < 2 {
                q += 1;
            }
            return 0;
        }
        if typ != 22 {
            continue;
        }
        hpush(&buf[..l]);
        let mut off = 0usize;
        while off + 4 <= l {
            let mt = buf[off];
            let ml = ((buf[off + 1] as usize) << 16)
                | ((buf[off + 2] as usize) << 8)
                | buf[off + 3] as usize;
            if off + 4 + ml > l {
                break;
            }
            let body = &buf[off + 4..off + 4 + ml];
            if mt == 2 && ml >= 34 {
                sr.copy_from_slice(&body[2..34]);
                let sid = body[34] as usize;
                if 35 + sid + 3 <= ml {
                    let q = 35 + sid + 3;
                    if q + 2 <= ml {
                        let el = ((body[q] as usize) << 8) | body[q + 1] as usize;
                        let mut e = q + 2;
                        let end = (e + el).min(ml);
                        while e + 4 <= end {
                            let id = ((body[e] as usize) << 8) | body[e + 1] as usize;
                            let ln = ((body[e + 2] as usize) << 8) | body[e + 3] as usize;
                            if id == 0x0017 {
                                ems = true;
                            }
                            e += 4 + ln;
                        }
                    }
                }
            } else if mt == 11 {
                let mut p = 3usize;
                let total = ((body[0] as usize) << 16) | ((body[1] as usize) << 8) | body[2] as usize;
                let mut k = 0usize;
                while p + 3 <= 3 + total && k < 4 {
                    let cl = ((body[p] as usize) << 16)
                        | ((body[p + 1] as usize) << 8)
                        | body[p + 2] as usize;
                    if p + 3 + cl > body.len() || cl > 2048 {
                        break;
                    }
                    unsafe {
                        let d = &mut *(&raw mut CERT[k]);
                        d[..cl].copy_from_slice(&body[p + 3..p + 3 + cl]);
                        CLEN[k] = cl;
                    }
                    k += 1;
                    p += 3 + cl;
                }
            } else if mt == 12 && ml >= 40 {
                let curve = ((body[1] as u16) << 8) | body[2] as u16;
                let pl = body[3] as usize;
                let poff = 4 + pl;
                if body[0] == 3 && curve == 0x001D && (pl == 32 || pl == 65) && poff + 2 <= body.len() {
                    if poff + 4 <= body.len() {
                        let sl = ((body[poff + 2] as usize) << 8) | body[poff + 3] as usize;
                        if poff + 4 + sl <= body.len() {
                            if pl == 65 {
                                peer.copy_from_slice(&body[5..37]);
                            } else {
                                peer.copy_from_slice(&body[4..36]);
                            }
                            if verify_ske(&body[poff + 4..poff + 4 + sl], &cr, &sr, &body[..poff]) {
                                ske_ok = true;
                            }
                        }
                    }
                }
            } else if mt == 14 {
                done = true;
            }
            off += 4 + ml;
        }
    }
    if !ske_ok {
        tlog("fail ske");
        return 0;
    }
    if !chain_ok(host) {
        tlog("fail chain");
        return 0;
    }

    let mut priv_k = [0u8; 32];
    let mut i = 0;
    while i < 32 {
        priv_k[i] = sha256(&[cr[i], sr[i], 0x35])[0];
        i += 1;
    }
    let base = {
        let mut b = [0u8; 32];
        b[0] = 9;
        b
    };
    let cpub = x25519(&priv_k, &base);
    let shared = x25519(&priv_k, &peer);
    let mut ckem = [0u8; 37];
    ckem[0] = 16;
    ckem[3] = 33;
    ckem[4] = 32;
    ckem[5..37].copy_from_slice(&cpub);
    hpush(&ckem[..37]);

    let mut seed = [0u8; 64];
    seed[..32].copy_from_slice(&cr);
    seed[32..].copy_from_slice(&sr);
    let mut master = [0u8; 48];
    if ems {
        let sh = sha256(hand_bytes());
        prf(&shared, b"extended master secret", &sh, &mut master);
    } else {
        prf(&shared, b"master secret", &seed, &mut master);
    }
    let mut seed2 = [0u8; 64];
    seed2[..32].copy_from_slice(&sr);
    seed2[32..].copy_from_slice(&cr);
    let mut kb = [0u8; 40];
    prf(&master, b"key expansion", &seed2, &mut kb);
    let mut ck = [0u8; 16];
    let mut sk = [0u8; 16];
    let mut civ = [0u8; 4];
    let mut siv = [0u8; 4];
    ck.copy_from_slice(&kb[0..16]);
    sk.copy_from_slice(&kb[16..32]);
    civ.copy_from_slice(&kb[32..36]);
    siv.copy_from_slice(&kb[36..40]);

    {
        let mut i = 0usize;
        while i < 48 {
            i += 1;
        }
    }
    if !send_rec(&mut t, 22, 0x0303, &ckem[..37]) {
        tlog("fail send cke");
        return 0;
    }
    if !send_rec(&mut t, 20, 0x0303, &[1]) {
        tlog("fail send ccs");
        return 0;
    }
    unsafe { SO = 0 };

    let hfin = sha256(hand_bytes());
    let mut vd = [0u8; 12];
    prf(&master, b"client finished", &hfin, &mut vd);
    let mut fin = [0u8; 16];
    fin[0] = 20;
    fin[3] = 12;
    fin[4..16].copy_from_slice(&vd);
    hpush(&fin[..16]);
    let mut enc = [0u8; 64];
    enc[..16].copy_from_slice(&fin);
    let ct = crate::tls::aes_gcm_seal_rec(&ck, &civ, unsafe { SO }, 22, &mut enc, 16);

    if !send_rec(&mut t, 22, 0x0303, &enc[..ct]) {
        tlog("fail send fin");
        return 0;
    }

    let mut srv_ok = false;
    let mut ccs_seen = false;
    let mut inner = [0u8; 6000];
    let mut body2 = [0u8; 6000];
    while !srv_ok {
        let (typ, l) = match read_rec(&mut t, &mut inner) {
            Some(v) => v,
            None => { tlog("srv read none"); break; }
        };
        if typ == 21 {
            tlog("srv alert");
            return 0;
        }
        if typ == 20 {
            ccs_seen = true;
            unsafe { SI = 0 };
            continue;
        }
        if !ccs_seen {
            if typ == 22 {
                hpush(&inner[..l]);
            }
            continue;
        }
        if l < 16 {
            continue;
        }
        let bl = match aes_gcm_open_rec(&sk, &siv, unsafe { SI - 1 }, typ, &inner[..l], &mut body2) {
            Some(v) => v,
            None => {
                tlog("srv decrypt fail");
                return 0;
            }
        };
        if typ == 22 && bl >= 16 && body2[0] == 20 {
            let hsrv = sha256(hand_bytes());
            let mut vd2 = [0u8; 12];
            prf(&master, b"server finished", &hsrv, &mut vd2);
            if &body2[4..16] == &vd2 {
                srv_ok = true;
            } else {
                tlog("srv fin mismatch");
                return 0;
            }
        }
    }
    if !srv_ok {
        tlog("srv no fin");
        return 0;
    }

    let mut req = [0u8; 300];
    let mut rl = 0usize;
    let parts: [&str; 6] = [
        "GET ",
        path,
        " HTTP/1.1\r\nHost: ",
        host,
        "\r\nConnection: close\r\n\r\n",
        "",
    ];
    for p in parts.iter() {
        for c in p.bytes() {
            if rl < 299 {
                req[rl] = c;
                rl += 1;
            }
        }
    }
    let mut arec = [0u8; 400];
    arec[..rl].copy_from_slice(&req[..rl]);
    let at = crate::tls::aes_gcm_seal_rec(&ck, &civ, 1, 23, &mut arec, rl);
    if !send_rec(&mut t, 23, 0x0303, &arec[..at]) {
        tlog("fail send req");
        return 0;
    }

    let mut total = 0usize;
    let mut seq_app = 2u64;
    loop {
        let (typ, l) = match read_rec(&mut t, &mut inner) {
            Some(v) => v,
            None => break,
        };
        if typ == 21 || l < 16 {
            break;
        }
        let bl = match aes_gcm_open_rec(&sk, &siv, unsafe { SI - 1 }, typ, &inner[..l], &mut body2) {
            Some(v) => v,
            None => { tlog("app decrypt fail"); break; }
        };
        let m = bl.min(out.len() - total);
        out[total..total + m].copy_from_slice(&body2[..m]);
        total += m;
        if total >= out.len() {
            break;
        }
    }
    let _ = seq_app;
    if total == 0 { tlog("no data"); }
    total
}
