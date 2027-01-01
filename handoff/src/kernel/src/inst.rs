use crate::ata;

static MBRH: &[u8] = include_bytes!("../res/mbrh.bin");
static STAGE2: &[u8] = include_bytes!("../res/stage2.bin");
pub const HDR: usize = 9;
const S2: u64 = 8;

fn secs(n: usize) -> u64 {
    ((n + 511) / 512) as u64
}

pub fn need(klen: usize, rlen: usize) -> u64 {
    10 + secs(klen) + secs(rlen)
}

pub unsafe fn install(d: &ata::Disk, base: u64, ksrc: usize, klen: usize, rsrc: usize, rlen: usize) -> bool {
    install_lic(d, base, ksrc, klen, rsrc, rlen, b"trial-7d")
}

pub unsafe fn install_lic(d: &ata::Disk, base: u64, ksrc: usize, klen: usize, rsrc: usize, rlen: usize, lic: &[u8]) -> bool {
    let ks = secs(klen);
    let rs = secs(rlen);
    if base < 1 || base + need(klen, rlen) > d.sectors {
        return false;
    }
    let mut mbr = [0u8; 512];
    let old = ata::read(d, 0, &mut mbr);
    if !old || mbr[510] != 0x55 || mbr[511] != 0xAA {
        mbr = [0u8; 512];
    }
    let n = MBRH.len().min(446);
    let mut i = 0;
    while i < n {
        mbr[i] = MBRH[i];
        i += 1;
    }
    let o = 446 + 16;
    let ln = (need(klen, rlen) - 1) as u32;
    mbr[o] = 0;
    mbr[o + 1] = 0xFE;
    mbr[o + 2] = 0xFF;
    mbr[o + 3] = 0xFF;
    mbr[o + 4] = 0x0B;
    mbr[o + 5] = 0xFE;
    mbr[o + 6] = 0xFF;
    mbr[o + 7] = 0xFF;
    let s32 = (base as u32).to_le_bytes();
    let l32 = ln.to_le_bytes();
    let mut j = 0;
    while j < 4 {
        mbr[o + 8 + j] = s32[j];
        mbr[o + 12 + j] = l32[j];
        j += 1;
    }
    mbr[510] = 0x55;
    mbr[511] = 0xAA;
    if !ata::write(d, 0, &mbr) {
        return false;
    }
    let mut buf = [0u8; 512];
    let mut si = 0u64;
    while si < S2 {
        let off = (si as usize) * 512;
        buf = [0u8; 512];
        let mut k = 0;
        while k < 512 {
            let p = off + k;
            if p < STAGE2.len() {
                buf[k] = STAGE2[p];
            }
            k += 1;
        }
        if !ata::write(d, base + 1 + si, &buf) {
            return false;
        }
        let mut rb = [0u8; 512];
        let rok = ata::read(d, base + 1 + si, &mut rb);
        if !rok || rb != buf {
            if si == 0 {
                ata::dbg("wr-verify-fail", base + 1 + si, rok);
            }
            return false;
        }
        si += 1;
    }
    let mut h = [0u8; 512];
    let fields: [u32; 8] = [
        0x3446_4857,
        2,
        10,
        ks as u32,
        (10 + ks) as u32,
        rs as u32,
        klen as u32,
        rlen as u32,
    ];
    let mut f = 0;
    while f < 8 {
        let v = fields[f].to_le_bytes();
        let mut k = 0;
        while k < 4 {
            h[f * 4 + k] = v[k];
            k += 1;
        }
        f += 1;
    }
    if !ata::write(d, base + HDR as u64, &h) {
        return false;
    }
    let mut lba = base + 10;
    let mut done = 0usize;
    while done < klen {
        buf = [0u8; 512];
        let mut k = 0;
        while k < 512 {
            if done + k < klen {
                buf[k] = *((ksrc + done + k) as *const u8);
            }
            k += 1;
        }
        if !ata::write(d, lba, &buf) {
            return false;
        }
        lba += 1;
        done += 512;
    }
    let mut done = 0usize;
    while done < rlen {
        buf = [0u8; 512];
        let mut k = 0;
        while k < 512 {
            if done + k < rlen {
                buf[k] = *((rsrc + done + k) as *const u8);
            }
            k += 1;
        }
        if !ata::write(d, lba, &buf) {
            return false;
        }
        lba += 1;
        done += 512;
    }
    let mut lb = [0u8; 512];
    lb[0] = b'W';
    lb[1] = b'F';
    lb[2] = b'L';
    lb[3] = b'1';
    let mut m = 0;
    while m < lic.len() && m < 500 {
        lb[8 + m] = lic[m];
        m += 1;
    }
    let _ = ata::write(d, lba, &lb);
    true
}

// 返回值：0 通过；1 后台拒绝（未注册/待审批/停用/码无效等）；2 后台不可用。
// 注意：不可用必须与拒绝分开，桌面端要明确提示“未放行”，不能静默当成成功。
pub const NET_OK: u8 = 0;
pub const NET_DENIED: u8 = 1;
pub const NET_UNAVAILABLE: u8 = 2;

fn backend_get(path: &str, out: &mut [u8]) -> usize {
    // 与云更新/激活一致走 HTTPS(443)，TLS 失败时才由 fetch_at 回退到明文 HTTP。
    crate::cloud::fetch_at("os.mcwfcc.win", 443, path, out)
}

// 激活码沿用原格式 XXXX-XXXX-XX-XXX-XXXX，并真正请求后台 /api/activate。
pub fn activate_ex(code: &str) -> u8 {
    let mut path = [0u8; 128];
    let pre = b"/api/activate?code=";
    let mut i = 0;
    while i < pre.len() {
        path[i] = pre[i];
        i += 1;
    }
    let c = code.as_bytes();
    let mut j = 0;
    while j < c.len() && i < 120 {
        path[i] = c[j];
        i += 1;
        j += 1;
    }
    let ps = match core::str::from_utf8(&path[..i]) {
        Ok(v) => v,
        Err(_) => return NET_DENIED,
    };
    let mut out = [0u8; 512];
    let n = backend_get(ps, &mut out);
    if n < 4 {
        return NET_UNAVAILABLE;
    }
    if contains(&out[..n], b"\"ok\":true") {
        NET_OK
    } else {
        NET_DENIED
    }
}

pub fn activate(code: &str) -> bool {
    activate_ex(code) == NET_OK
}

fn dev_path(pre: &[u8], dev: &str, path: &mut [u8; 128]) -> Option<usize> {
    let mut i = 0;
    while i < pre.len() && i < path.len() {
        path[i] = pre[i];
        i += 1;
    }
    let c = dev.as_bytes();
    let mut j = 0;
    while j < c.len() && i < path.len() - 1 {
        path[i] = c[j];
        i += 1;
        j += 1;
    }
    Some(i)
}

fn dev_gate(pre: &[u8], dev: &str) -> u8 {
    let mut path = [0u8; 128];
    let i = match dev_path(pre, dev, &mut path) {
        Some(v) => v,
        None => return NET_DENIED,
    };
    let ps = match core::str::from_utf8(&path[..i]) {
        Ok(v) => v,
        Err(_) => return NET_DENIED,
    };
    let mut out = [0u8; 512];
    let n = backend_get(ps, &mut out);
    if n < 4 {
        return NET_UNAVAILABLE;
    }
    if contains(&out[..n], b"\"ok\":true") {
        NET_OK
    } else {
        NET_DENIED
    }
}

// 试用与测试版只对后台状态为 active 的已注册开发者开放；每次校验都实时询问后台。
pub fn trial_ex(dev: &str) -> u8 {
    dev_gate(b"/api/trial?dev=", dev)
}

pub fn beta_check(dev: &str) -> u8 {
    dev_gate(b"/api/beta/check?dev=", dev)
}

fn contains(h: &[u8], n: &[u8]) -> bool {
    if n.len() > h.len() {
        return false;
    }
    let mut i = 0;
    while i + n.len() <= h.len() {
        let mut j = 0;
        let mut ok = true;
        while j < n.len() {
            if h[i + j] != n[j] {
                ok = false;
                break;
            }
            j += 1;
        }
        if ok {
            return true;
        }
        i += 1;
    }
    false
}

fn own_part(d: &ata::Disk, need: u64) -> Option<u64> {
    let mut mbr = [0u8; 512];
    if !ata::read(d, 0, &mut mbr) || mbr[510] != 0x55 || mbr[511] != 0xAA {
        return None;
    }
    let mut i = 0;
    while i < 4 {
        let o = 446 + i * 16;
        if mbr[o + 4] == 0x0B {
            let st = u32::from_le_bytes([mbr[o + 8], mbr[o + 9], mbr[o + 10], mbr[o + 11]]) as u64;
            let ln = u32::from_le_bytes([mbr[o + 12], mbr[o + 13], mbr[o + 14], mbr[o + 15]]) as u64;
            if st >= 1 && ln + 4096 >= need && ln <= need + 4096 && st + need <= d.sectors {
                return Some(st);
            }
        }
        i += 1;
    }
    None
}

pub fn install_first_lic(lic: &[u8]) -> bool {
    let d = match ata::probe(true) {
        Some(d) => d,
        None => return false,
    };
    let lay = ata::layout(&d);
    unsafe {
        let klen = crate::KERNEL_LEN;
        let rlen = crate::RAM_LEN;
        let need = need(klen, rlen) + 8;
        if let Some(b) = own_part(&d, need) {
            if install_lic(&d, b, crate::KERNEL_SRC, klen, crate::main_ramdisk(), rlen, lic) {
                crate::console::puts("[inst] reinstalled at lba=");
                crate::put_num(b);
                crate::console::puts("\nPASS install-to-disk\n");
                return true;
            }
        }
        let mut i = 0;
        while i < lay.nfree {
            if lay.free[i].1 > need {
                let base = lay.free[i].0 + lay.free[i].0 % 8;
                if install_lic(&d, base, crate::KERNEL_SRC, klen, crate::main_ramdisk(), rlen, lic) {
                    crate::console::puts("[inst] installed at lba=");
                    crate::put_num(base);
                    crate::console::puts(" lic=");
                    let mut k = 0;
                    while k < lic.len() {
                        crate::arch::serial_putc(lic[k]);
                        k += 1;
                    }
                    crate::console::puts("\nPASS install-to-disk\n");
                    return true;
                }
            }
            i += 1;
        }
    }
    false
}

pub fn install_first() -> bool {
    let d = match ata::probe(true) {
        Some(d) => d,
        None => return false,
    };
    let lay = ata::layout(&d);
    unsafe {
        let klen = crate::KERNEL_LEN;
        let rlen = crate::RAM_LEN;
        let need = need(klen, rlen) + 8;
        let mut i = 0;
        while i < lay.nfree {
            if lay.free[i].1 > need {
                let base = lay.free[i].0 + lay.free[i].0 % 8;
                if install_lic(&d, base, crate::KERNEL_SRC, klen, crate::main_ramdisk(), rlen, b"trial-7d") {
                    crate::console::puts("[inst] installed at lba=");
                    crate::put_num(base);
                    crate::console::puts("\nPASS install-to-disk\n");
                    return true;
                }
            }
            i += 1;
        }
    }
    false
}

pub fn reboot() -> ! {
    unsafe {
        core::arch::asm!("out dx, al", in("dx") 0xCF9u16, in("al") 0x06u8, options(nomem, nostack));
        loop {
            core::arch::asm!("hlt");
        }
    }
}

pub fn boot_hook() {
    unsafe {
        let w = crate::wfs::Wfs::new(crate::main_ramdisk());
        if !w.valid() || w.find("install.flg").is_none() {
            return;
        }
        crate::console::puts("[inst] auto install requested\n");
        let _ = install_first_lic(b"trial-7d");
        crate::console::puts("[inst] auto done\n");
    }
}
