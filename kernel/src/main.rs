// wfOS x64 微内核 —— 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
#![no_std]
#![no_main]
mod arch;
mod console;
mod desktop;
mod font;
mod mm;
mod net;
mod wfs;
mod wfo;

use core::panic::PanicInfo;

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
}

const RAMDISK: usize = 0x80000;
const WFX_MAGIC: u32 = 0x3258_4657;
const USTACK: u64 = 0x80_0008_0000;
const USTACK_SZ: u64 = 0x8000;

static mut STAGE: [u8; 0x20000] = [0; 0x20000];

#[no_mangle]
pub extern "C" fn kmain(bi: *const BootInfo) -> ! {
    unsafe { arch::serial_init() };
    arch::serial_putc(b'a');
    unsafe { core::ptr::write_volatile(0xFD000000 as *mut u32, 0x00FF00) };
    arch::serial_putc(b'p');
    let b = unsafe { &*bi };
    console::init(b.fb as usize as *mut u32, b.w, b.h, b.pitch);
    arch::serial_putc(b'b');
    unsafe { arch::init() };
    arch::serial_putc(b'c');
    console::puts_color("wfOS x64  (c) 2026 WenFan_wfcc\n", console::ACC);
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

    let w = wfs::Wfs::new(RAMDISK);
    if !w.valid() {
        console::puts("ramdisk: no WFS volume\n");
        halt();
    }
    console::puts("wfs: volume mounted at 0x80000\n");
    w.list(|ino, nm| {
        console::puts("  file ");
        console::puts(str_of(nm));
        console::puts(" inode ");
        put_num(ino as u64);
        console::puts("\n");
    });
    console::puts("\n");

    unsafe { net::init() };
    arch::serial_putc(b'n');

    run("hello.wfx");
    run("pehost.wfx");
    console::puts_color("\n[kernel] desktop\n", console::ACC);
    unsafe { desktop::run(b.fb as usize as *mut u32, b.w, b.h, b.pitch) };
    halt();
}

fn str_of(b: &[u8]) -> &str {
    core::str::from_utf8(b).unwrap_or("?")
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
    if mem > 0x40_0000 {
        return None;
    }
    unsafe {
        mm::map_user(mm::USER_BASE, mem + 24);
        mm::write_user(mm::USER_BASE, &stage[..24]);
        mm::write_user(mm::USER_BASE + 24, &stage[24..n]);
    }
    Some((entry, mem))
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
    let w = wfs::Wfs::new(RAMDISK);
    match w.find(name) {
        Some(ino) => w.read(ino, buf as *mut u8, cap as usize) as u64,
        None => u64::MAX,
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
    console::puts_color("\nKERNEL PANIC ", 0x00FF6060);
    if let Some(l) = info.location() {
        console::puts(l.file());
        console::putc(b':');
        put_num(l.line() as u64);
    }
    console::puts("\n");
    halt()
}
