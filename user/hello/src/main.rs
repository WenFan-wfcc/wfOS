// wfOS x64 ring3 演示程序 —— 版权所有 (c) 2026 WenFan_wfcc
#![no_std]
#![no_main]
use libsys as s;

#[no_mangle]
pub extern "C" fn _start() -> ! {
    s::write(b"[hello] ring3 user process on wfOS x64\n");
    let mut fb = [0u32; 5];
    s::fb_info(&mut fb);
    s::write(b"[hello] framebuffer ");
    let mut n = fb[1];
    let mut digits = [0u8; 10];
    let mut i = 10;
    while n > 0 {
        i -= 1;
        digits[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    s::write(&digits[i..]);
    s::write(b"x");
    n = fb[2];
    i = 10;
    while n > 0 {
        i -= 1;
        digits[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    s::write(&digits[i..]);
    s::write(b"\n[hello] exit\n");
    s::exit(0)
}

#[panic_handler]
fn panic(_i: &core::panic::PanicInfo) -> ! {
    s::write(b"[user] panic\n");
    s::exit(99)
}
