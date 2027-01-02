// wfOS x64 UEFI 引导器 —— 版权所有 (c) 2026 WenFan_wfcc
// 取 GOP 帧缓冲 → 读 EFI/BOOT 同盘的 kernel.bin 与 ramdisk.wfs → 建恒等映射 → 交接内核
#![no_std]
#![no_main]

use core::panic::PanicInfo;

mod crypto;
#[path = "../../../kernel/src/rsa.rs"]
mod rsa;
#[path = "../../../kernel/src/wfa_key.rs"]
mod wfa_key;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}

#[repr(C)]
pub struct Guid {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

static LI_GUID: Guid = Guid {
    d1: 0x5b1b31a1,
    d2: 0x9562,
    d3: 0x11d2,
    d4: [0x8e, 0x3f, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
};
static SFS_GUID: Guid = Guid {
    d1: 0x964e5b22,
    d2: 0x6459,
    d3: 0x11d2,
    d4: [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
};
static GOP_GUID: Guid = Guid {
    d1: 0x9042a9de,
    d2: 0x23dc,
    d3: 0x4a38,
    d4: [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
};
static ACPI20_GUID: Guid = Guid {
    d1: 0x8868e871,
    d2: 0xe4f1,
    d3: 0x11d3,
    d4: [0xbc, 0x22, 0x00, 0x80, 0xc7, 0x3c, 0x88, 0x81],
};
static ACPI10_GUID: Guid = Guid {
    d1: 0xeb9d2d30,
    d2: 0x2d88,
    d3: 0x11d3,
    d4: [0x9a, 0x16, 0x00, 0x90, 0x27, 0x3f, 0xc1, 0x4d],
};

fn guid_eq(a: &Guid, b: &Guid) -> bool {
    a.d1 == b.d1 && a.d2 == b.d2 && a.d3 == b.d3 && a.d4 == b.d4
}

/// 从 UEFI 系统配置表里取固件提供的 ACPI RSDP（优先 ACPI 2.0）。
unsafe fn find_acpi_rsdp(st: *mut SystemTable) -> u64 {
    let mut i = 0usize;
    while i < (*st).n_tab {
        let e = ((*st).tab as *const u8).add(i * 24);
        let g = &*(e as *const Guid);
        let p = core::ptr::read_unaligned(e.add(16) as *const u64);
        if guid_eq(g, &ACPI20_GUID) {
            return p;
        }
        if guid_eq(g, &ACPI10_GUID) && p != 0 {
            return p;
        }
        i += 1;
    }
    0
}

#[repr(C)]
pub struct Header {
    sig: u64,
    rev: u32,
    size: u32,
    crc: u32,
    rsv: u32,
}

#[repr(C)]
pub struct SystemTable {
    hdr: Header,
    vendor: *mut u16,
    fw_rev: u32,
    conin_h: usize,
    conin: usize,
    conout_h: usize,
    conout: usize,
    conerr_h: usize,
    conerr: usize,
    rt: usize,
    bs: usize,
    n_tab: usize,
    tab: usize,
}

#[repr(C)]
pub struct BootServices {
    hdr: Header,
    raise: usize,
    restore: usize,
    alloc_pages: usize,
    free_pages: usize,
    get_map: usize,
    alloc_pool: usize,
    free_pool: usize,
    create_event: usize,
    set_timer: usize,
    wait_event: usize,
    signal_event: usize,
    close_event: usize,
    check_event: usize,
    install_proto: usize,
    reinstall_proto: usize,
    uninstall_proto: usize,
    handle_proto: usize,
    reserved: usize,
    reg_notify: usize,
    locate_handle: usize,
    locate_devpath: usize,
    install_cfg: usize,
    load_image: usize,
    start_image: usize,
    exit: usize,
    unload_image: usize,
    exit_bs: usize,
    monotonic: usize,
    stall: usize,
    watchdog: usize,
    connect: usize,
    disconnect: usize,
    open_proto: usize,
    close_proto: usize,
    proto_info: usize,
    protos_per_handle: usize,
    locate_handle_buf: usize,
    locate_proto: usize,
    install_multi: usize,
    uninstall_multi: usize,
    crc32: usize,
    copy_mem: usize,
    set_mem: usize,
    create_event_ex: usize,
}

#[repr(C)]
pub struct GopMode {
    max: u32,
    mode: u32,
    info: *mut GopInfo,
    size: usize,
    fb: usize,
    fb_size: usize,
}

#[repr(C)]
pub struct GopInfo {
    ver: u32,
    w: u32,
    h: u32,
    fmt: u32,
    px: [u32; 4],
    ppsl: u32,
}

#[repr(C)]
pub struct Gop {
    query: usize,
    set_mode: usize,
    blt: usize,
    mode: *mut GopMode,
}

#[repr(C)]
pub struct FileProto {
    rev: u64,
    open: usize,
    close: usize,
    delete: usize,
    read: usize,
    write: usize,
    setpos: usize,
    getpos: usize,
    info: usize,
    setinfo: usize,
    flush: usize,
    del: usize,
}

#[repr(C)]
pub struct SimpleFs {
    rev: u64,
    open_volume: usize,
}

#[repr(C)]
pub struct LoadedImage {
    rev: u32,
    parent: usize,
    sys: usize,
    dev: usize,
}

type Status = usize;

fn out_b(b: u8) {
    unsafe { core::arch::asm!("out dx, al", in("dx") 0x3F8u16, in("al") b, options(nomem, nostack)) }
}

fn out_s(s: &str) {
    for b in s.bytes() {
        out_b(b);
    }
}

fn out_hex(mut v: u64) {
    let mut buf = [b'0'; 16];
    let mut i = 16;
    while i > 0 {
        i -= 1;
        let d = (v & 0xf) as u8;
        buf[i] = if d < 10 { b'0' + d } else { b'a' + d - 10 };
        v >>= 4;
    }
    for b in buf {
        out_b(b);
    }
}

fn out_u32(mut v: u32) {
    let mut buf = [0u8; 10];
    let mut i = 10usize;
    if v == 0 { out_b(b'0'); return; }
    while v > 0 && i > 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    let mut k = i;
    while k < 10 { out_b(buf[k]); k += 1; }
}

fn out_hash(h: &[u8; 32]) {
    let hs = b"0123456789abcdef";
    let mut i = 0;
    while i < 32 {
        out_b(hs[(h[i] >> 4) as usize]);
        out_b(hs[(h[i] & 0xF) as usize]);
        i += 1;
    }
}

fn halt() -> ! {
    loop {
        unsafe {
            core::arch::asm!("hlt", options(nomem, nostack));
        }
    }
}

fn field<'a>(p: &'a [u8], key: &[u8]) -> Option<&'a [u8]> {
    let mut i = 0usize;
    while i < p.len() {
        let s = i;
        while i < p.len() && p[i] != b'\n' {
            i += 1;
        }
        let line = &p[s..i];
        if line.len() > key.len() && &line[..key.len()] == key && line[key.len()] == b'=' {
            return Some(&line[key.len() + 1..]);
        }
        i += 1;
    }
    None
}

fn unhex32(s: &[u8], out: &mut [u8; 32]) -> bool {
    if s.len() != 64 {
        return false;
    }
    let hv = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    };
    let mut i = 0usize;
    while i < 32 {
        let hi = match hv(s[i * 2]) {
            Some(v) => v,
            None => return false,
        };
        let lo = match hv(s[i * 2 + 1]) {
            Some(v) => v,
            None => return false,
        };
        out[i] = (hi << 4) | lo;
        i += 1;
    }
    true
}

fn size_eq(s: &[u8], v: usize) -> bool {
    if s.is_empty() {
        return false;
    }
    let mut x = 0usize;
    for &c in s {
        if !(b'0'..=b'9').contains(&c) {
            return false;
        }
        x = match x.checked_mul(10).and_then(|y| y.checked_add((c - b'0') as usize)) {
            Some(y) => y,
            None => return false,
        };
    }
    x == v
}

/// 用 owner 公钥验证 image.sig（RSA-2048 PKCS#1 v1.5 / SHA-256），再比对内核与内存盘的 SHA-256 与大小。
fn parse_u32(mut b: &[u8]) -> u32 {
    let mut v = 0u32;
    let mut any = false;
    while !b.is_empty() && b[0] >= b'0' && b[0] <= b'9' {
        v = v.saturating_mul(10).saturating_add((b[0] - b'0') as u32);
        b = &b[1..];
        any = true;
    }
    if any { v } else { 0 }
}

unsafe fn verify_image(root: *mut FileProto, kn: usize, rn: usize) -> bool {
    let sig_addr = 0x600000usize;
    let mut nm = [0u16; 64];
    wstr("\\image.sig", &mut nm);
    let sn = load_file(root, &nm, sig_addr, 4096);
    if sn < 16 + 256 {
        out_s("[uefi] image signature FAIL: image.sig missing or too short\r\n");
        return false;
    }
    let b = core::slice::from_raw_parts(sig_addr as *const u8, sn);
    if &b[..8] != b"WFIMG001" {
        out_s("[uefi] image signature FAIL: bad manifest magic\r\n");
        return false;
    }
    let ver = u32::from_le_bytes([b[8], b[9], b[10], b[11]]);
    let plen = u32::from_le_bytes([b[12], b[13], b[14], b[15]]) as usize;
    if ver != 1 || plen == 0 || 16 + plen + 256 != sn {
        out_s("[uefi] image signature FAIL: bad manifest layout\r\n");
        return false;
    }
    let payload = &b[16..16 + plen];
    let sig = &b[16 + plen..];
    if !rsa::verify(&wfa_key::RELEASE_N, &wfa_key::RELEASE_E, sig, payload) {
        out_s("[uefi] image signature FAIL: not signed by owner release key\r\n");
        return false;
    }
    // 防回滚：签名清单必须声明 img_ver 且不低于引导器内置最低版本
    const MIN_IMG_VER: u32 = 2;
    let iv = match field(payload, b"img_ver") {
        Some(v) => parse_u32(v),
        None => 0,
    };
    if iv < MIN_IMG_VER {
        out_s("[uefi] image signature FAIL: image version too old (rollback refused)\r\n");
        return false;
    }
    let ks = match field(payload, b"kernel_sha256") {
        Some(v) => v,
        None => return false,
    };
    let rs = match field(payload, b"ramdisk_sha256") {
        Some(v) => v,
        None => return false,
    };
    let mut kh_exp = [0u8; 32];
    let mut rh_exp = [0u8; 32];
    if !unhex32(ks, &mut kh_exp) || !unhex32(rs, &mut rh_exp) {
        out_s("[uefi] image signature FAIL: malformed hash field\r\n");
        return false;
    }
    let ksz = match field(payload, b"kernel_size") {
        Some(v) => v,
        None => return false,
    };
    let rsz = match field(payload, b"ramdisk_size") {
        Some(v) => v,
        None => return false,
    };
    if !size_eq(ksz, kn) || !size_eq(rsz, rn) {
        out_s("[uefi] image signature FAIL: size does not match signed manifest\r\n");
        return false;
    }
    let kb = core::slice::from_raw_parts(0x100000usize as *const u8, kn);
    let kh = crypto::sha256(kb);
    if kh != kh_exp {
        out_s("[uefi] image signature FAIL: kernel SHA-256 mismatch (tampered?)\r\n");
        return false;
    }
    let rb = core::slice::from_raw_parts(0x2100000usize as *const u8, rn);
    let rh = crypto::sha256(rb);
    if rh != rh_exp {
        out_s("[uefi] image signature FAIL: ramdisk SHA-256 mismatch (tampered?)\r\n");
        return false;
    }
    out_s("[uefi] image signature OK owner=1 img_ver=");
    out_u32(iv);
    out_s(" kernel_sha256=");
    out_hash(&kh);
    out_s(" ramdisk_sha256=");
    out_hash(&rh);
    out_s("\r\n");
    true
}

unsafe fn call3(f: usize, a: usize, b: usize, c: usize) -> Status {
    let p: extern "efiapi" fn(usize, usize, usize) -> Status = core::mem::transmute(f);
    p(a, b, c)
}

unsafe fn call4(f: usize, a: usize, b: usize, c: usize, d: usize) -> Status {
    let p: extern "efiapi" fn(usize, usize, usize, usize) -> Status = core::mem::transmute(f);
    p(a, b, c, d)
}

unsafe fn alloc_at(bs: *mut BootServices, addr: usize, pages: usize) -> bool {
    let mut got = addr;
    let st = call4(
        (*bs).alloc_pages,
        2,
        2,
        pages,
        core::ptr::addr_of_mut!(got) as usize,
    );
    st == 0 && got == addr
}

unsafe fn load_file(root: *mut FileProto, name: &[u16], dst: usize, cap: usize) -> usize {
    let mut f: *mut FileProto = core::ptr::null_mut();
    let open: extern "efiapi" fn(usize, usize, usize, u64, u64) -> Status = core::mem::transmute((*root).open);
    if open(root as usize, core::ptr::addr_of_mut!(f) as usize, name.as_ptr() as usize, 1, 0) != 0 {
        return 0;
    }
    let mut total = 0usize;
    loop {
        let want = cap - total;
        if want == 0 {
            break;
        }
        let mut n = want;
        let read: extern "efiapi" fn(usize, usize, usize) -> Status = core::mem::transmute((*f).read);
        if read(f as usize, core::ptr::addr_of_mut!(n) as usize, dst + total) != 0 || n == 0 {
            break;
        }
        total += n;
    }
    let close: extern "efiapi" fn(usize) -> Status = core::mem::transmute((*f).close);
    close(f as usize);
    total
}

unsafe fn wstr(s: &str, buf: &mut [u16; 64]) {
    let mut i = 0;
    for c in s.bytes() {
        if i >= 62 {
            break;
        }
        buf[i] = c as u16;
        i += 1;
    }
    buf[i] = 0;
}

#[export_name = "efi_main"]
pub extern "efiapi" fn efi_main(image: usize, st: *mut SystemTable) -> Status {
    out_s("WenFan OS UEFI loader\r\n");
    unsafe {
        let bs = (*st).bs as *mut BootServices;

        let mut gop: *mut Gop = core::ptr::null_mut();
        if call3((*bs).locate_proto, core::ptr::addr_of!(GOP_GUID) as usize, 0, core::ptr::addr_of_mut!(gop) as usize) != 0 {
            out_s("no gop\r\n");
            return 1;
        }
        let qm: extern "efiapi" fn(usize, u32, usize, usize) -> Status = core::mem::transmute((*gop).query);
        let sm: extern "efiapi" fn(usize, u32) -> Status = core::mem::transmute((*gop).set_mode);
        let mut best = u32::MAX;
        let mut bestpx = 0u32;
        let mut mi = 0u32;
        while mi < (*(*gop).mode).max {
            let mut inf: *mut GopInfo = core::ptr::null_mut();
            let mut isz = 0usize;
            if qm(gop as usize, mi, core::ptr::addr_of_mut!(isz) as usize, core::ptr::addr_of_mut!(inf) as usize) == 0 {
                let mw = (*inf).w;
                let mh = (*inf).h;
                let mf = (*inf).fmt;
                // 选固件提供的最大的 32bpp 线性模式，最高支持 3840x2160（4K）。
                if mw <= 3840 && mh <= 2160 && (mf == 0 || mf == 1) && mw * mh > bestpx && mw >= 1024 {
                    bestpx = mw * mh;
                    best = mi;
                }
            }
            mi += 1;
        }
        if best != u32::MAX {
            let _ = sm(gop as usize, best);
        }
        let mode = (*gop).mode;
        let info = (*mode).info;
        let w = (*info).w;
        let h = (*info).h;
        let fb = (*mode).fb as u32;
        let mut li: *mut LoadedImage = core::ptr::null_mut();
        if call3((*bs).handle_proto, image, core::ptr::addr_of!(LI_GUID) as usize, core::ptr::addr_of_mut!(li) as usize) != 0 {
            out_s("no li\r\n");
            return 2;
        }
        let mut sfs: *mut SimpleFs = core::ptr::null_mut();
        if call3((*bs).handle_proto, (*li).dev, core::ptr::addr_of!(SFS_GUID) as usize, core::ptr::addr_of_mut!(sfs) as usize) != 0 {
            out_s("no fs\r\n");
            return 3;
        }
        let mut root: *mut FileProto = core::ptr::null_mut();
        let ov: extern "efiapi" fn(usize, usize) -> Status = core::mem::transmute((*sfs).open_volume);
        if ov(sfs as usize, core::ptr::addr_of_mut!(root) as usize) != 0 {
            out_s("no vol\r\n");
            return 4;
        }

        let mut nm = [0u16; 64];
        wstr("\\kernel.bin", &mut nm);
        // 2.1.x 高位布局：内核 0x100000，WFS 内存盘 0x2100000，页表 0x2000000。
        // 低 1MB 只保留 UEFI 进入长模式前的引导数据（GDT/引导栈等）。
        let kn = load_file(root, &nm, 0x100000, 0x6E0000);
        if kn < 4096 {
            out_s(" no kernel\r\n");
            return 6;
        }
        wstr("\\ramdisk.wfs", &mut nm);
        let rn = load_file(root, &nm, 0x2100000, 0x800000);
        if rn < 1024 {
            out_s(" no ramdisk\r\n");
            return 8;
        }
        if !verify_image(root, kn, rn) {
            out_s("[uefi] boot refused: system image is not trusted\r\n");
            halt();
        }
        // BOOTINFO+48：告诉内核“本次 UEFI 启动已完成 owner 镜像验签”
        (0x5000usize as *mut u32).add(12).write(1);
        let rsdp = find_acpi_rsdp(st);
        (0x5000usize as *mut u64).add(7).write(rsdp);
        out_s("[uefi] acpi_rsdp=0x");
        out_hex(rsdp);
        out_s("\r\n");

        let pt = 0x2000000usize as *mut u64;
        let mut i = 0usize;
        while i < 6 * 512 {
            pt.add(i).write(0);
            i += 1;
        }
        pt.write(0x2010000 | 3);
        let pdpt = 0x2010000usize as *mut u64;
        let mut i = 0usize;
        while i < 4 {
            pdpt.add(i).write((0x2020000 + i * 0x1000) as u64 | 3);
            i += 1;
        }
        let mut a = 0u64;
        let mut k = 0usize;
        while k < 2048 {
            (0x2020000usize as *mut u64).add(k).write(a | 0x83);
            a += 0x200000;
            k += 1;
        }

        let mut map_sz = 0usize;
        let mut key = 0usize;
        let mut dsz = 0usize;
        let mut dver = 0u32;
        let gm: extern "efiapi" fn(usize, usize, usize, usize) -> Status = core::mem::transmute((*bs).get_map);
        gm(
            core::ptr::addr_of_mut!(map_sz) as usize,
            0,
            core::ptr::addr_of_mut!(key) as usize,
            core::ptr::addr_of_mut!(dsz) as usize,
        );
        let map_sz = map_sz + 8192;
        let buf = 0x7e0000usize;
        let mut sz = map_sz;
        gm(
            core::ptr::addr_of_mut!(sz) as usize,
            buf,
            core::ptr::addr_of_mut!(key) as usize,
            core::ptr::addr_of_mut!(dsz) as usize,
        );
        let _ = dver;
        let ebs: extern "efiapi" fn(usize, usize) -> Status = core::mem::transmute((*bs).exit_bs);
        if ebs(image, key) != 0 {
            out_s("ebs fail\r\n");
            return 7;
        }

        let bi = 0x5000usize as *mut u32;
        bi.write(0x3446_4857);
        bi.add(1).write(fb);
        bi.add(2).write(w);
        bi.add(3).write(h);
        bi.add(4).write(w * 4);
        bi.add(5).write(32);
        bi.add(6).write(kn as u32);
        bi.add(7).write(rn as u32);
        core::arch::asm!("mov cr3, {pt}", "nop", pt = in(reg) 0x2000000usize);
        GDT_PTR.base = &GDT as *const _ as u64;
        core::arch::asm!(
            "lgdt [{gp}]",
            "mov ax, 0x10",
            "mov ds, ax",
            "mov es, ax",
            "mov ss, ax",
            "push 0x08",
            "mov rax, 0x100000",
            "push rax",
            "retfq",
            gp = in(reg) core::ptr::addr_of!(GDT_PTR),
            options(noreturn)
        );
    }
}

static GDT: [u64; 3] = [0, 0x00AF_9A00_0000_FFFF, 0x00CF_9200_0000_FFFF];

#[repr(C, packed)]
pub struct Dp {
    limit: u16,
    base: u64,
}

static mut GDT_PTR: Dp = Dp { limit: 23, base: 0 };
