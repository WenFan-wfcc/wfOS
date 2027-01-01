// wfOS x64 · 文档：DOCX(ZIP+XML) / TXT 读取 · WenFan_wfcc
use crate::inflate;
use crate::wfs::Wfs;

#[link_section = ".bigbss"]
static mut FBUF: [u8; 262144] = [0; 262144];
static mut XBUF: [u8; 262144] = [0; 262144];
static mut TBUF: [u8; 65536] = [0; 65536];

pub fn read_file(name: &str) -> Option<&'static [u8]> {
    unsafe {
        let w = Wfs::new(crate::main_ramdisk());
        if !w.valid() {
            return None;
        }
        let ino = w.find(name)?;
        let n = w.read(ino, FBUF.as_mut_ptr(), FBUF.len());
        if n == 0 {
            return None;
        }
        Some(&FBUF[..n])
    }
}

fn le16(d: &[u8], o: usize) -> usize {
    d[o] as usize | (d[o + 1] as usize) << 8
}
fn le32(d: &[u8], o: usize) -> usize {
    d[o] as usize | (d[o + 1] as usize) << 8 | (d[o + 2] as usize) << 16 | (d[o + 3] as usize) << 24
}

pub fn unzip(d: &[u8], want: &str) -> Option<&'static [u8]> {
    let mut o = 0;
    while o + 30 <= d.len() {
        if le32(d, o) != 0x0403_4b50 {
            o += 1;
            continue;
        }
        let method = le16(d, o + 8);
        let csz = le32(d, o + 18);
        let nl = le16(d, o + 26);
        let el = le16(d, o + 28);
        let name_at = o + 30;
        if name_at + nl > d.len() {
            return None;
        }
        let name = core::str::from_utf8(&d[name_at..name_at + nl]).ok()?;
        let ds = name_at + nl + el;
        if ds + csz > d.len() {
            return None;
        }
        if name == want {
            unsafe {
                if method == 0 {
                    XBUF[..csz].copy_from_slice(&d[ds..ds + csz]);
                    return Some(&XBUF[..csz]);
                }
                let n = inflate::raw(&d[ds..ds + csz], &mut XBUF)?;
                return Some(&XBUF[..n]);
            }
        }
        o = ds + csz;
    }
    None
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    let mut i = 0;
    while i + n.len() <= h.len() {
        if &h[i..i + n.len()] == n {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn is_zip(d: &[u8]) -> bool {
    d.len() > 4 && d[0] == b'P' && d[1] == b'K'
}

pub fn doc_text(name: &str) -> Option<&'static str> {
    let d = read_file(name)?;
    unsafe {
        let src: &[u8] = if is_zip(d) {
            match find(d, b"<w:document") {
                Some(p) => {
                    let rest = &d[p..];
                    let e = match find(rest, b"</w:document>") {
                        Some(q) => q + 13,
                        None => rest.len(),
                    };
                    &rest[..e]
                }
                None => unzip(d, "word/document.xml")?,
            }
        } else {
            d
        };
        let m = src.len().min(XBUF.len() - 2);
        XBUF[..m].copy_from_slice(&src[..m]);
        let mut n = 0usize;
        let mut i = 0usize;
        let mut in_tag = false;
        while i < m {
            let c = XBUF[i];
            if in_tag {
                if c == b'>' {
                    in_tag = false;
                    if i >= 3 && XBUF[i - 3] == b'w' && XBUF[i - 2] == b':' && XBUF[i - 1] == b'p' {
                        if n > 0 && XBUF[n - 1] != b'\n' {
                            XBUF[n] = b'\n';
                            n += 1;
                        }
                    }
                }
                i += 1;
                continue;
            }
            if c == b'<' {
                in_tag = true;
                i += 1;
                continue;
            }
            if c >= 0x20 || c == b'\n' || c >= 0x80 {
                XBUF[n] = if c == b'\n' { b' ' } else { c };
                n += 1;
            }
            i += 1;
        }
        while n > 0 && XBUF[n - 1] == b'\n' {
            n -= 1;
        }
        XBUF[n] = b'\n';
        n += 1;
        Some(core::str::from_utf8(&XBUF[..n]).unwrap_or(""))
    }
}

// ---- 表格 / 演示 / 老格式 ----
static mut TB2: [u8; 65536] = [0; 65536];

fn push(out: &mut [u8], n: &mut usize, c: u8) {
    if *n < out.len() {
        out[*n] = c;
        *n += 1;
    }
}

fn pick(src: &[u8], tag: &[u8], out: &mut [u8], n: &mut usize, sep: u8) {
    let mut o = 0;
    let tl = tag.len();
    while o + tl + 1 < src.len() {
        if &src[o..o + tl] == tag && src[o + tl] == b'>' {
            let s = o + tl + 1;
            let mut e = s;
            while e < src.len() && src[e] != b'<' {
                e += 1;
            }
            if e > s {
                let mut k = s;
                while k < e {
                    let c = src[k];
                    if c >= 0x20 || c >= 0x80 {
                        push(out, n, if c == b'\n' { b' ' } else { c });
                    }
                    k += 1;
                }
                push(out, n, sep);
            }
            o = e.max(o + tl);
        } else {
            o += 1;
        }
    }
}

fn cut_zw(out: &'static mut [u8], n: usize) -> &'static str {
    unsafe { core::str::from_utf8(&out[..n.min(out.len())]).unwrap_or("") }
}

fn sheet_text(src: &[u8]) -> &'static str {
    unsafe {
        let out = &mut TB2;
        let mut n = 0usize;
        let mut o = 0usize;
        while o + 4 < src.len() {
            if &src[o..o + 3] == b"<c " || &src[o..o + 3] == b"<c>" {
                let mut e = o;
                while e < src.len() && src[e] != b'>' {
                    e += 1;
                }
                let mut t = e + 1;
                let mut closed = false;
                while t + 3 < src.len() {
                    if &src[t..t + 3] == b"<t>" {
                        let s = t + 3;
                        let mut q = s;
                        while q < src.len() && src[q] != b'<' {
                            q += 1;
                        }
                        push(out, &mut n, b'\t');
                        let mut k = s;
                        while k < q {
                            push(out, &mut n, src[k]);
                            k += 1;
                        }
                        closed = true;
                        t = q;
                        break;
                    }
                    if &src[t..t + 3] == b"<v>" {
                        let s = t + 3;
                        let mut q = s;
                        while q < src.len() && src[q] != b'<' {
                            q += 1;
                        }
                        push(out, &mut n, b'\t');
                        let mut k = s;
                        while k < q {
                            push(out, &mut n, src[k]);
                            k += 1;
                        }
                        closed = true;
                        t = q;
                        break;
                    }
                    if src[t] == b'/' {
                        break;
                    }
                    t += 1;
                }
                if !closed {
                    push(out, &mut n, b'\t');
                }
                o = t.max(e);
                continue;
            }
            if &src[o..o + 4] == b"<row" {
                push(out, &mut n, b'\n');
                o += 4;
                continue;
            }
            o += 1;
        }
        cut_zw(out, n)
    }
}

fn slide_text(src: &[u8]) -> &'static str {
    unsafe {
        let out = &mut TB2;
        let mut n = 0usize;
        pick(src, b"<a:t", out, &mut n, b'\n');
        cut_zw(out, n)
    }
}

static mut FATB: [u32; 4096] = [0; 4096];

fn ole_stream(d: &[u8], want: &[u16]) -> Option<&'static [u8]> {
    if d.len() < 512 || d[0] != 0xD0 || d[1] != 0xCF || d[2] != 0x11 || d[3] != 0xE0 {
        return None;
    }
    let ssz = 1usize << (le16(d, 30) & 0x0F);
    if ssz != 512 && ssz != 4096 {
        return None;
    }
    let sec = |s: usize| 512 + s * ssz;
    let mut nf = 0usize;
    let mut k = 0usize;
    while k < 109 && nf < 4096 {
        let s = le32(d, 76 + k * 4);
        if s >= 0xFFFF_FFFE {
            break;
        }
        let off = sec(s);
        if off + ssz > d.len() {
            break;
        }
        let mut j = 0;
        while j < ssz / 4 && nf < 4096 {
            unsafe {
                let p = &raw mut FATB;
                (*p)[nf] = le32(d, off + j * 4) as u32;
            }
            nf += 1;
            j += 1;
        }
        k += 1;
    }
    let dir = le32(d, 48);
    let mut cur = dir;
    let mut guard = 0;
    while cur < 0xFFFF_FFFE && guard < 512 {
        let off = sec(cur);
        if off + ssz > d.len() {
            return None;
        }
        let mut e = 0;
        while e + 128 <= ssz {
            let ep = off + e;
            let typ = d[ep + 66];
            let nl = le16(d, ep + 64) as usize;
            if typ == 2 && nl >= 2 {
                let mut m = true;
                let mut i = 0;
                while i < want.len() && i < nl / 2 - 1 {
                    let u = le16(d, ep + i * 2);
                    if u != want[i] as usize {
                        m = false;
                    }
                    i += 1;
                }
                if m && nl / 2 - 1 == want.len() {
                    let st = le32(d, ep + 116);
                    let sz = le32(d, ep + 120);
                    if sz < 4096 {
                        return None;
                    }
                    unsafe {
                        let out = &mut TB2;
                        let mut n = 0usize;
                        let mut c2 = st;
                        let mut g2 = 0;
                        while c2 < 0xFFFF_FFFE && n < out.len() && g2 < 4096 {
                            let o2 = sec(c2);
                            if o2 + ssz > d.len() {
                                break;
                            }
                            let take = ssz.min(sz - n);
                            out[n..n + take].copy_from_slice(&d[o2..o2 + take]);
                            n += take;
                            let p = &raw const FATB;
                            let nxt = (*p).get(c2).copied().unwrap_or(0xFFFF_FFFE);
                            c2 = nxt as usize;
                            g2 += 1;
                        }
                        return Some(&out[..n]);
                    }
                }
            }
            e += 128;
        }
        let p = &raw const FATB;
        cur = unsafe { (*p).get(cur).copied().unwrap_or(0xFFFF_FFFE) } as usize;
        guard += 1;
    }
    None
}

fn has16(d: &[u8]) -> bool {
    let mut z = 0;
    let mut t = 0;
    let mut i = 1;
    while i < d.len().min(4096) {
        if d[i] == 0 {
            z += 1;
        }
        t += 1;
        i += 2;
    }
    t > 8 && z * 4 > t * 3
}

fn scan_run(d: &[u8], wide: bool) -> &'static str {
    unsafe {
        let out = &mut TB2;
        let mut n = 0usize;
        let step = if wide { 2 } else { 1 };
        let mut i = 0usize;
        let mut run = 0usize;
        while i + step <= d.len() {
            let c = if wide {
                let lo = d[i];
                let hi = d[i + 1];
                if hi != 0 {
                    0u8
                } else {
                    lo
                }
            } else {
                d[i]
            };
            let ok = (c >= 0x20 && c < 0x7F) || (c >= 0x80 && !wide);
            if ok {
                run += 1;
                push(out, &mut n, c);
            } else {
                if run >= 3 {
                    push(out, &mut n, b'\n');
                }
                run = 0;
            }
            i += step;
        }
        cut_zw(out, n)
    }
}

pub fn any_text(name: &str) -> Option<&'static str> {
    let d = read_file(name)?;
    if is_zip(d) {
        if let Some(x) = unzip(d, "word/document.xml") {
            return doc_text(name);
        }
        if let Some(x) = unzip(d, "xl/worksheets/sheet1.xml") {
            return Some(sheet_text(x));
        }
        if let Some(x) = unzip(d, "ppt/slides/slide1.xml") {
            return Some(slide_text(x));
        }
        if let Some(x) = unzip(d, "ppt/slides/slide2.xml") {
            return Some(slide_text(x));
        }
        return None;
    }
    if d.len() > 512 && d[0] == 0xD0 && d[1] == 0xCF {
        for w in [&b"WordDocument"[..], &b"Workbook"[..], &b"PowerPoint Document"[..]] {
            let mut u = [0u16; 24];
            let mut i = 0;
            while i < w.len() {
                u[i] = w[i] as u16;
                i += 1;
            }
            if let Some(s) = ole_stream(d, &u[..w.len()]) {
                let wide = has16(s);
                return Some(scan_run(s, wide));
            }
        }
        return Some(scan_run(d, has16(d)));
    }
    Some(scan_run(d, has16(d)))
}
