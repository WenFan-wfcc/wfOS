// wfOS x64 微内核 —— 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
#![no_std]
#![no_main]
mod arch;
mod console;
mod bsod;
mod drivers;
mod catalog;
mod pci;
mod acpi;
mod desktop;
mod font;
mod inflate;
mod png;
mod g3d;
mod cloud;
mod crypto;
mod rsa;
mod roots;
mod roothash;
mod tlsec;
mod tls;
mod tlsclient;
mod ec;
mod sh;
mod ttf;
mod office;

mod mm;
mod mouse;
mod persist;
mod ata;
mod ahci;
mod nvme;
mod uhci;
mod xhci;
mod ehci;
mod hda;
mod inst;
mod sec;
mod net;
mod wfs;
mod reg;
mod store;
mod peinfo;
mod wfo;
mod windll;
mod chat;
mod pinyin;
mod wfa;

use core::panic::PanicInfo;

#[cfg(wfos_require_uefi)]
const REQUIRE_UEFI: bool = true;
#[cfg(not(wfos_require_uefi))]
const REQUIRE_UEFI: bool = false;

core::arch::global_asm!(include_str!("entry.asm"));

#[repr(C)]
pub struct BootInfo {
    magic: u32,
    fb: u32,
    w: u32,
    h: u32,
    pitch: u32,
    bpp: u32,
    kernel_bytes: u32,
    ramdisk_bytes: u32,
    e820n: u32,
    e820a: u32,
    map_top: u64,
    verified: u32,
    rsdp: u64,
}

// 2.1.x 高位布局：内核 0x100000，页表 0x2000000，WFS 内存盘 0x2100000。
// 低 1MB 只保留引导阶段，不再放内核、内存盘或最终页表。
const RAMDISK: usize = 0x210_0000;
pub static mut RAM_TOP: u64 = 0x0400_0000;
const RAMDISK_SRC: usize = 0x210_0000;
pub static mut KERNEL_SRC: usize = 0x10_0000;
pub static mut KERNEL_LEN: usize = 0;
pub static mut RAM_LEN: usize = 0;
const RAMDISK_BYTES: usize = 0xAC00;

pub fn main_ramdisk() -> usize {
    RAMDISK
}
const WFX_MAGIC: u32 = 0x3258_4657;
const USTACK: u64 = 0x80_0008_0000;
const USTACK_SZ: u64 = 0x8000;

pub static mut DISK_N: usize = 0;
pub static mut DISK0_SECT: u64 = 0;
pub static mut DISK0_FREE: [(u64, u64); 4] = [(0, 0); 4];
pub static mut DISK0_NFREE: usize = 0;
pub static mut DISK0_PARTS: [(u64, u64, u8); 4] = [(0, 0, 0); 4];
pub static mut DISK0_NPARTS: usize = 0;

unsafe fn probe_ram() -> u64 {
    let bi = &*(0x5000 as *const BootInfo);
    let mut top = 0u64;
    let mut i = 0usize;
    if bi.e820a != 0 && bi.e820n > 0 {
        let mut n = bi.e820n as usize;
        if n > 200 {
            n = 200;
        }
        while i < n {
            let p = (bi.e820a as usize + i * 24) as *const u8;
            let base = core::ptr::read_unaligned(p as *const u64);
            let len = core::ptr::read_unaligned(p.add(8) as *const u64);
            let ty = core::ptr::read_unaligned(p.add(16) as *const u32);
            if ty == 1 && base.saturating_add(len) > top {
                top = base + len;
            }
            i += 1;
        }
        console::puts("[mem] e820 n=");
        put_num(bi.e820n as u64);
        console::puts(" usable_top=");
        put_num(top);
        if bi.map_top != 0 {
            console::puts(" map_top=");
            put_num(bi.map_top);
            if top > bi.map_top {
                top = bi.map_top;
                console::puts(" capped");
            }
        }
        console::puts("\n");
        if top > 0x0300_0000 {
            return top;
        }
    }
    let mut ok = 0x0400_0000u64;
    let mut a = 0x0400_0000u64;
    while a < 0xE000_0000 {
        let p = a as *mut u32;
        core::ptr::write_volatile(p, 0x5A5A_1234);
        if core::ptr::read_volatile(p) != 0x5A5A_1234 {
            break;
        }
        core::ptr::write_volatile(p, 0xA5A5_4321);
        if core::ptr::read_volatile(p) != 0xA5A5_4321 {
            break;
        }
        ok = a + 0x0800_000;
        a += 0x0800_000;
    }
    ok
}

fn probe_disk() {
    let d = match ata::probe(true) {
        Some(d) => d,
        None => {
            console::puts("[disk] no ATA master device\n");
            return;
        }
    };
    // 配置盘自动排除：带 WFCFG 魔数，或全零且 ≤4096 扇区的小盘，不列为安装候选。
    let mut b0 = [0u8; 512];
    let mut blank = ata::read(&d, 0, &mut b0);
    if blank {
        let mut i = 0usize;
        while i < 512 {
            if b0[i] != 0 { blank = false; break; }
            i += 1;
        }
    }
    let is_cfg = &b0[0..8] == b"WFCFG001" || (blank && d.sectors > 0 && d.sectors <= 4096);
    if is_cfg {
        console::puts("[disk] kind=");
        console::puts(match d.kind {
            ata::Kind::Sata => "sata",
            ata::Kind::Nvme => "nvme",
            _ => "ide",
        });
        console::puts(" sectors=");
        put_num(d.sectors);
        console::puts(" config-disk excluded from installer\n");
        return;
    }
    let lay = ata::layout(&d);
    unsafe {
        DISK_N = 1;
        DISK0_SECT = d.sectors;
        DISK0_NFREE = lay.nfree;
        DISK0_FREE = lay.free;
        let mut n = 0;
        let mut i = 0;
        while i < 4 {
            if let Some(pp) = lay.parts[i].as_ref() {
                DISK0_PARTS[n] = (pp.start, pp.len, pp.ty);
                n += 1;
            }
            i += 1;
        }
        DISK0_NPARTS = n;
    }
    console::puts("[disk] kind=");
    console::puts(match d.kind {
        ata::Kind::Sata => "sata",
        ata::Kind::Nvme => "nvme",
        _ => "ide",
    });
    console::puts(" lba48=");
    put_num(d.lba48 as u64);
    console::puts(" sectors=");
    put_num(d.sectors);
    console::puts(" unallocated=");
    put_num(lay.nfree as u64);
    let mut i = 0;
    while i < lay.nfree {
        console::puts(" +");
        put_num(lay.free[i].0);
        console::puts("/");
        put_num(lay.free[i].1);
        i += 1;
    }
    console::puts("\n");
}

static mut STAGE: [u8; 0x20000] = [0; 0x20000];

#[no_mangle]
pub extern "C" fn kmain(bi: *const BootInfo) -> ! {
    unsafe { arch::serial_init() };
    let b = unsafe { &*bi };
    console::init(b.fb as usize as *mut u32, b.w, b.h, b.pitch);
    console::set_bpp(b.bpp);
    console::quiet_on();
    unsafe { arch::init() };
    console::puts_color("WenFan OS  (c) 2026 WenFan_wfcc\n", console::ACC);
    console::puts("kernel: long mode, 4GiB identity map, PML4 user window\n");
    console::puts("display: ");
    put_num(b.w as u64);
    console::puts("x");
    put_num(b.h as u64);
    console::puts("x");
    put_num(b.bpp as u64);
    console::puts(" pitch ");
    put_num(b.pitch as u64);
    console::puts("\n\n");
    {
        let uefi_ok = b.magic == 0x3446_4857 && b.verified != 0;
        if REQUIRE_UEFI && !uefi_ok {
            console::puts_color("[boot] policy=require-uefi: BIOS/unsigned image path refused\n", 0x00FF6060);
            halt();
        }
        if !REQUIRE_UEFI && !uefi_ok {
            console::puts_color("[boot] policy=allow-unsigned-bios (BIOS path has no image signature)\n", 0x00FFC860);
        }
    }
    unsafe {
        KERNEL_LEN = b.kernel_bytes as usize;
        RAM_LEN = b.ramdisk_bytes as usize;
    }
    unsafe {
        let t = probe_ram();
        RAM_TOP = t;
        mm::set_top(t);
        console::puts("[mem] 物理内存 ≈ ");
        put_num(t >> 20);
        console::puts(" MB，可用页 ");
        put_num(mm::free_pages());
        console::puts("\n");
        if t < 0x1000_0000 {
            console::puts_color("[mem] 低于 256MB：自动启用低配渲染\n", 0x00FFC860);
            desktop::set_lite(true);
        }
    }
    probe_disk();
    persist::load();
    persist::opt_load();
    sh::restore_mask(persist::opt_mask());
    {
        desktop::slog("[pkg] stored=");
        desktop::slogu(persist::pkg_count() as u64);
        desktop::slog("\n");
    }

    if RAMDISK_SRC != RAMDISK {
        unsafe {
            core::ptr::copy_nonoverlapping(
                RAMDISK_SRC as *const u8,
                RAMDISK as *mut u8,
                RAMDISK_BYTES,
            )
        }
    }
    let w = wfs::Wfs::new(RAMDISK);
    if !w.valid() {
        console::puts("ramdisk: no WFS volume\n");
        halt();
    }
    console::puts("wfs: volume mounted at 0x");
    put_hex(RAMDISK as u64);
    console::puts(" size ");
    put_num(unsafe { RAM_LEN } as u64);
    console::puts("\n");
    {
        let (p, f) = w.write_selftest();
        console::puts("[wfs] write ");
        put_num(p as u64);
        console::puts(" PASS / ");
        put_num(f as u64);
        console::puts(" FAIL\n");
    }
    persist::uf_init();
    inst::boot_hook();
    w.list(|ino, nm| {
        console::puts("  file ");
        console::puts(str_of(nm));
        console::puts(" inode ");
        put_num(ino as u64);
        console::puts("\n");
    });
    console::puts("\n");

    {
        extern "C" {
            static __kernel_end: u8;
        }
        let ke = unsafe { &__kernel_end as *const u8 as u64 };
        console::puts("[mem] 内核镜像末尾 0x");
        put_hex(ke);
        console::puts("  内核文件 ");
        put_num(unsafe { KERNEL_LEN } as u64);
        console::puts(" B  内存盘 0x");
        put_hex(RAMDISK as u64);
        console::puts("  页表 0x");
        put_hex(0x200_0000);
        console::puts("\n");
        if ke > arch::KSTACK_BASE {
            console::puts_color(" 已侵入栈区，请收紧镜像\n", 0x00FF6060);
        } else {
            console::puts("\n");
        }
    }
    crypto::selftest();
    tls::selftest();
    sec::selftest();
    {
        let (p, f) = reg::selftest();
        desktop::slog("[reg] ");
        desktop::slogu(p as u64);
        desktop::slog(" PASS / ");
        desktop::slogu(f as u64);
        desktop::slog(" FAIL\n");
    }
    {
        let r = ec::selftest();
        desktop::slog("[ec] ");
        desktop::slog(if r == 0 { "P256 OK\n" } else { "P256 FAIL\n" });
        desktop::slogu(r as u64);
        desktop::slog("\n");
    }
    {
        let (p, f) = chat::selftest();
        desktop::slog("[chat] ");
        desktop::slogu(p as u64);
        desktop::slog(" PASS / ");
        desktop::slogu(f as u64);
        desktop::slog(" FAIL\n");
    }
    {
        let (p, f) = wfa::selftest();
        desktop::slog("[wfa] ");
        desktop::slogu(p as u64);
        desktop::slog(" PASS / ");
        desktop::slogu(f as u64);
        desktop::slog(" FAIL\n");
    }
    {
        let (b, p, ok) = drivers::init();
        desktop::slog("[drv] builtin=");
        desktop::slogu(b as u64);
        desktop::slog(" planned=");
        desktop::slogu(p as u64);
        desktop::slog(" owner_sig=");
        desktop::slogu(ok as u64);
        desktop::slog("\n");
    }
    {
        let bi = unsafe { &*(0x5000 as *const BootInfo) };
        desktop::slog("[boot] uefi_verified=");
        desktop::slogu(if bi.magic == 0x3446_4857 { bi.verified as u64 } else { 0 });
        desktop::slog("\n");
    }
    {
        let (b, w, o, ok) = catalog::init();
        desktop::slog("[catalog] builtin=");
        desktop::slogu(b as u64);
        desktop::slog(" wfa=");
        desktop::slogu(w as u64);
        desktop::slog(" official=");
        desktop::slogu(o as u64);
        desktop::slog(" owner_sig=");
        desktop::slogu(ok as u64);
        desktop::slog("\n");
    }
    {
        let n = pci::scan();
        desktop::slog("[pci] devices=");
        desktop::slogu(n as u64);
        desktop::slog("\n");
    }
    {
        let bi = unsafe { &*(0x5000 as *const BootInfo) };
        acpi::set_hint(if bi.magic == 0x3446_4857 { bi.rsdp } else { 0 });
        let n = acpi::init();
        desktop::slog("[acpi] tables=");
        desktop::slogu(n as u64);
        desktop::slog(" xsdt=");
        desktop::slogu(acpi::xsdt() as u64);
        desktop::slog(" lapic=");
        desktop::slogu(acpi::lapic() as u64);
        desktop::slog(" ioapic=");
        desktop::slogu(acpi::ioapic() as u64);
        desktop::slog(" iso=");
        desktop::slogu(acpi::iso() as u64);
        desktop::slog(" hpet=");
        desktop::slogu(acpi::has_hpet() as u64);
        desktop::slog(" mcfg=");
        desktop::slogu(acpi::has_mcfg() as u64);
        desktop::slog("\n");
    }
    {
        let (p, f) = peinfo::selftest();
        desktop::slog("[pe] ");
        desktop::slogu(p as u64);
        desktop::slog(" PASS / ");
        desktop::slogu(f as u64);
        desktop::slog(" FAIL\n");
    }
    unsafe { net::init() };
    {
        uhci::init();
        xhci::init();
        ehci::init();
        let (k, m) = uhci::hid_present();
        desktop::slog("[uhci] kbd=");
        desktop::slogu(k as u64);
        desktop::slog(" mouse=");
        desktop::slogu(m as u64);
        desktop::slog("\n");
    }
    {
        hda::init();
        desktop::slog("[hda] ready=");
        desktop::slogu(hda::ready() as u64);
        desktop::slog("\n");
    }
    {
        desktop::slog("[drv] bound=");
        desktop::slogu(pci::bound_count() as u64);
        desktop::slog(" pci=");
        desktop::slogu(pci::count() as u64);
        desktop::slog("\n");
    }
    {
        cloud::config();
    }

    run("hello.wfx");
    run("pehost.wfx");
    run("attack.wfx");
    console::puts_color("[sec] 用户态越权访问已被隔离，系统继续运行\n", console::ACC);
    console::puts_color("\n[kernel] desktop\n", console::ACC);
    unsafe { desktop::run(b.fb as usize as *mut u32, b.w, b.h, b.pitch, b.bpp) };
    halt();
}

fn str_of(b: &[u8]) -> &str {
    core::str::from_utf8(b).unwrap_or("?")
}

static mut CTGT: [u8; 32] = [0; 32];
static mut CTLEN: usize = 0;

pub fn set_compat(name: &str) {
    let b = name.as_bytes();
    let n = b.len().min(31);
    unsafe {
        CTGT[..n].copy_from_slice(&b[..n]);
        CTLEN = n;
    }
}

pub static mut DIAG: bool = false;

pub fn diag() -> bool {
    unsafe { core::ptr::read_volatile(&raw const DIAG) }
}

fn run(name: &str) {
    console::puts_color("[kernel] run ", console::ACC);
    console::puts(name);
    console::puts("\n");
    match load_wfx(name) {
        Some((entry, mem)) => {
            unsafe {
                mm::map_user(USTACK, USTACK_SZ);
                let sp = USTACK + USTACK_SZ - 8;
                console::puts("  loaded mem=");
                put_num(mem);
                console::puts(" entry=0x");
                put_hex(entry);
                console::puts("\n");
                arch::wf_run_user(entry, sp);
            }
            console::puts("  exit ok\n\n");
        }
        None => console::puts("  load failed\n\n"),
    }
}

fn load_wfx(name: &str) -> Option<(u64, u64)> {
    let w = wfs::Wfs::new(RAMDISK);
    let ino = w.find(name)?;
    let stage = unsafe { &mut *(&raw mut STAGE) };
    let n = w.read(ino, stage.as_mut_ptr(), stage.len());
    if n < 24 {
        return None;
    }
    let magic = u32::from_le_bytes([stage[0], stage[1], stage[2], stage[3]]);
    if magic != WFX_MAGIC {
        return None;
    }
    let entry = u64::from_le_bytes(stage[8..16].try_into().ok()?);
    let mem = u64::from_le_bytes(stage[16..24].try_into().ok()?);
    if mem > 0x80_0000 {
        return None;
    }
    unsafe {
        mm::map_user(mm::USER_BASE, mem + 24);
        if !mm::write_user(mm::USER_BASE, &stage[..24]) {
            console::puts("  map failed (OOM)\n\n");
            return None;
        }
        mm::write_user(mm::USER_BASE + 24, &stage[24..n]);
    }
    Some((entry, mem))
}


static mut RBUF: [[u8; 96]; 4] = [[0; 96]; 4];
static mut RLEN: [usize; 4] = [0; 4];

unsafe fn uread_str(p: u64, cap: usize) -> &'static str {
    let mut n = 0;
    while n < cap {
        let c = *((p + n as u64) as *const u8);
        if c == 0 {
            break;
        }
        n += 1;
    }
    core::str::from_utf8(core::slice::from_raw_parts(p as *const u8, n)).unwrap_or("")
}

#[no_mangle]
pub extern "C" fn sys32_dispatch(id: u64, a1: u64, a2: u64, a3: u64, a4: u64) -> u64 {
    match id {
        1 => {
            let n = a3 as usize;
            let mut i = 0;
            while i < n {
                unsafe { console::putc(*((a2 + i as u64) as *const u8)) };
                i += 1;
            }
            if a4 != 0 {
                unsafe { *(a4 as *mut u32) = a3 as u32 };
            }
            1
        }
        2 => unsafe { arch::wf_user_exit_to_kernel() },
        3 => 1,
        4 => unsafe { arch::TICKS * 10 },
        48 => unsafe {
            let k = uread_str(a2, 90);
            if !reg::exists(k) {
                return 2;
            }
            let mut slot = 0;
            while slot < 4 && RLEN[slot] != 0 {
                slot += 1;
            }
            if slot >= 4 {
                return 3;
            }
            let n = k.len().min(90);
            RBUF[slot][..n].copy_from_slice(&k.as_bytes()[..n]);
            RLEN[slot] = n;
            if a4 != 0 {
                *(a4 as *mut u64) = (slot + 1) as u64;
            }
            0
        },
        49 => unsafe {
            let h = a1 as usize;
            if h == 0 || h > 4 || RLEN[h - 1] == 0 {
                return 2;
            }
            let key = core::str::from_utf8(&RBUF[h - 1][..RLEN[h - 1]]).unwrap_or("");
            let name = uread_str(a2, 64);
            let v = match reg::get(key, name) {
                Some(v) => v,
                None => return 2,
            };
            if a3 != 0 {
                *(a3 as *mut u32) = v.ty;
            }
            let d = v.data.as_bytes();
            let n = d.len().min(400);
            if a4 != 0 {
                core::ptr::copy_nonoverlapping(d.as_ptr(), a4 as *mut u8, n);
                *(a4 as *mut u8).add(n) = 0;
            }
            (n + 1) as u64
        },
        50 => 0,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn sys_dispatch(f: *mut u64) -> u64 {
    let nr = unsafe { *f };
    let a1 = unsafe { *f.add(1) };
    let a2 = unsafe { *f.add(2) };
    let a3 = unsafe { *f.add(3) };
    let a4 = unsafe { *f.add(4) };
    match nr {
        1 => unsafe { arch::wf_user_exit_to_kernel() },
        2 => {
            for i in 0..(a2 as usize) {
                unsafe { console::putc(*((a1 + i as u64) as *const u8)) };
            }
            0
        }
        3 => {
            for i in 0..(a2 as usize) {
                unsafe { arch::serial_putc(*((a1 + i as u64) as *const u8)) };
            }
            0
        }
        4 => get_file(a1, a2, a3, a4),
        51 => {
            let cap = a2 as usize;
            let n = unsafe { CTLEN.min(cap) };
            if n > 0 {
                unsafe {
                    let src: &[u8; 32] = &*core::ptr::addr_of!(CTGT);
                    let _ = mm::write_user(a1, &src[..n]);
                }
            }
            n as u64
        }
        5 => {
            unsafe { mm::map_user(a1, a2) };
            0
        }
        7 => {
            unsafe { mm::map_user32(a1, a2) };
            0
        }
        8 => {
            unsafe {
                arch::compat_enter();
                arch::wf_run_user32(a1, a2);
                arch::compat_leave();
            }
            0
        }
        6 => {
            let b = unsafe { &*(0x5000 as *const BootInfo) };
            let p = a1 as *mut u32;
            unsafe {
                *p = b.fb;
                *p.add(1) = b.w;
                *p.add(2) = b.h;
                *p.add(3) = b.pitch;
                *p.add(4) = b.bpp;
            }
            0
        }
        _ => u64::MAX,
    }
}

fn get_file(name_ptr: u64, name_len: u64, buf: u64, cap: u64) -> u64 {
    if name_len == 0 || name_len > 64 || buf < mm::USER_BASE || buf >= mm::USER_TOP {
        return u64::MAX;
    }
    let nm = unsafe { core::slice::from_raw_parts(name_ptr as *const u8, name_len as usize) };
    let name = match core::str::from_utf8(nm) {
        Ok(s) => s,
        Err(_) => return u64::MAX,
    };
    if RAMDISK_SRC != RAMDISK {
        unsafe {
            core::ptr::copy_nonoverlapping(
                RAMDISK_SRC as *const u8,
                RAMDISK as *mut u8,
                RAMDISK_BYTES,
            )
        }
    }
    let w = wfs::Wfs::new(RAMDISK);
    match w.find(name) {
        Some(ino) => w.read(ino, buf as *mut u8, cap as usize) as u64,
        None => u64::MAX,
    }
}

pub fn num_str(v: u64) -> &'static str {
    static mut BUF: [u8; 24] = [0; 24];
    unsafe {
        let b = &mut *(&raw mut BUF);
        let mut n = 0;
        let mut d = [0u8; 20];
        let mut x = v;
        if x == 0 {
            d[0] = b'0';
            n = 1;
        }
        while x > 0 {
            d[n] = b'0' + (x % 10) as u8;
            x /= 10;
            n += 1;
        }
        let mut i = 0;
        while i < n {
            b[i] = d[n - 1 - i];
            i += 1;
        }
        b[n] = 0;
        core::str::from_utf8_unchecked(&b[..n])
    }
}

fn put_num(mut v: u64) {
    let mut buf = [0u8; 20];
    let mut i = 20;
    if v == 0 {
        console::putc(b'0');
        return;
    }
    while v > 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    for b in &buf[i..] {
        console::putc(*b);
    }
}

fn put_hex(v: u64) {
    for s in (0..16).rev() {
        let d = ((v >> (s * 4)) & 0xF) as u8;
        console::putc(if d < 10 { b'0' + d } else { b'a' + d - 10 });
    }
}

fn halt() -> ! {
    loop {
        unsafe { core::arch::asm!("cli", "hlt") };
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let (file, line) = match info.location() {
        Some(l) => (l.file(), l.line()),
        None => ("unknown", 0),
    };
    crate::bsod::show_at("KERNEL_PANIC", file, line)
}
