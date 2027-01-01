// wfOS x64 用户态系统调用库 —— 版权所有 (c) 2026 WenFan_wfcc
#![no_std]
use core::arch::asm;

pub fn call(nr: u64, a1: u64, a2: u64, a3: u64, a4: u64) -> u64 {
    let r: u64;
    unsafe {
        asm!("int 0x40", inlateout("rax") nr => r, in("rdi") a1, in("rsi") a2,
             in("rdx") a3, in("r10") a4, lateout("rcx") _, lateout("r11") _);
    }
    r
}

pub fn write(s: &[u8]) -> u64 {
    call(2, s.as_ptr() as u64, s.len() as u64, 0, 0)
}

pub fn write_raw(p: *const u8, n: usize) -> u64 {
    call(2, p as u64, n as u64, 0, 0)
}

pub fn exit(code: u64) -> ! {
    call(1, code, 0, 0, 0);
    loop {}
}

pub fn get_file(name: &str, buf: &mut [u8]) -> i64 {
    let r = call(4, name.as_ptr() as u64, name.len() as u64, buf.as_mut_ptr() as u64, buf.len() as u64);
    if r == u64::MAX { -1 } else { r as i64 }
}

pub fn compat_target(buf: &mut [u8]) -> usize {
    call(51, buf.as_mut_ptr() as u64, buf.len() as u64, 0, 0) as usize
}

pub fn map(va: u64, len: u64) -> u64 {
    call(5, va, len, 0, 0)
}

pub fn map32(va: u64, len: u64) -> u64 {
    call(7, va, len, 0, 0)
}

pub fn run32(entry: u64, stack: u64) -> u64 {
    call(8, entry, stack, 0, 0)
}

pub fn fb_info(buf: &mut [u32; 5]) {
    call(6, buf.as_mut_ptr() as u64, 0, 0, 0);
}
