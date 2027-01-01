// wfOS x64 UEFI 引导器 —— 版权所有 (c) 2026 WenFan_wfcc
// 取 GOP 帧缓冲 → 读 EFI/BOOT 同盘的 kernel.bin 与 ramdisk.wfs → 建恒等映射 → 交接内核
#![no_std]
#![no_main]

use core::panic::PanicInfo;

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
        let rn = load_file(root, &nm, 0x2100000, 0xAC00);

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
