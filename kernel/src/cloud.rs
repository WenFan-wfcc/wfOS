// wfOS x64 · 云控 / 在线更新（HTTP 拉取清单，版本比对与远端开关）· WenFan_wfcc
use crate::net;
use crate::wfs::Wfs;

pub const VER: &str = "1.1.0";

#[link_section = ".bigbss"]
static mut BUF: [u8; 8192] = [0; 8192];
#[link_section = ".bigbss"]
static mut RAW: [u8; 8192] = [0; 8192];
static mut LEN: usize = 0;
static mut STATE: u8 = 0;
static mut HOST: [u8; 64] = [0; 64];
static mut HLEN: usize = 0;
static mut PORT: u16 = 80;
static mut PATH: [u8; 96] = [0; 96];
static mut PLEN: usize = 0;

pub fn state() -> u8 {
    unsafe { STATE }
}

fn set_host(h: &str) {
    unsafe {
        HLEN = h.len().min(63);
        HOST[..HLEN].copy_from_slice(&h.as_bytes()[..HLEN]);
    }
}

fn set_path(p: &str) {
    unsafe {
        PLEN = p.len().min(95);
        PATH[..PLEN].copy_from_slice(&p.as_bytes()[..PLEN]);
    }
}

pub fn config() {
    set_host("xiazai.mcwfcc.win");
    set_path("/wfos/update.txt");
    unsafe { PORT = 80 };
    let w = Wfs::new(crate::main_ramdisk());
    if !w.valid() {
        return;
    }
    if let Some(ino) = w.find("cloud.cfg") {
        let mut b = [0u8; 256];
        let n = w.read(ino, b.as_mut_ptr(), b.len());
        if let Ok(t) = core::str::from_utf8(&b[..n]) {
            for line in t.lines() {
                let line = line.trim();
                if let Some(v) = line.strip_prefix("host=") {
                    set_host(v);
                } else if let Some(v) = line.strip_prefix("port=") {
                    if let Ok(p) = v.parse::<u16>() {
                        unsafe { PORT = p };
                    }
                } else if let Some(v) = line.strip_prefix("path=") {
                    set_path(v);
                }
            }
        }
    }
}

pub fn host() -> &'static str {
    unsafe { core::str::from_utf8(&HOST[..HLEN]).unwrap_or("") }
}

pub fn body() -> &'static str {
    unsafe { core::str::from_utf8(&BUF[..LEN]).unwrap_or("") }
}

pub fn field(key: &str) -> &'static str {
    let b = body();
    for line in b.lines() {
        if let Some(v) = line.trim().strip_prefix(key) {
            if let Some(v) = v.strip_prefix('=') {
                return v.trim();
            }
        }
    }
    ""
}

fn parse_ip(s: &str) -> Option<[u8; 4]> {
    let mut r = [0u8; 4];
    let mut i = 0;
    for p in s.split('.') {
        if i >= 4 {
            return None;
        }
        r[i] = p.parse::<u8>().ok()?;
        i += 1;
    }
    if i == 4 {
        Some(r)
    } else {
        None
    }
}

pub fn check() -> u8 {
    unsafe {
        STATE = 1;
    }

    if !net::ready() {
        unsafe { STATE = 3 };
        return 3;
    }
    let h = host();
    let ip = match parse_ip(h) {
        Some(v) => v,
        None => match net::dns_a(h) {
            Some(v) => v,
            None => {
                unsafe { STATE = 3 };
                return 3;
            }
        },
    };
    let port = unsafe { PORT };
    let path = unsafe { core::str::from_utf8(&PATH[..PLEN]).unwrap_or("/") };
    let raw = unsafe { &mut *(&raw mut RAW) };

    let n = net::http_get(h, ip, port, path, raw);

    if n < 12 {
        unsafe { STATE = 3 };
        return 3;
    }
    let mut body_at = 0usize;
    let mut k = 0usize;
    while k + 3 < n {
        if raw[k] == b'\r' && raw[k + 1] == b'\n' && raw[k + 2] == b'\r' && raw[k + 3] == b'\n' {
            body_at = k + 4;
            break;
        }
        k += 1;
    }
    let body = &raw[body_at..n];
    let m = body.len().min(4096);
    unsafe {
        core::ptr::copy_nonoverlapping(body.as_ptr(), BUF.as_mut_ptr(), m);
        LEN = m;
        STATE = 2;
    }
    2
}

pub fn has_update() -> bool {
    let v = field("ver");
    !v.is_empty() && v != VER
}

pub fn flag3d() -> bool {
    let f = field("3d");
    f != "0"
}
