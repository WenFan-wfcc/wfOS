// wfOS · 攻防测试载荷：尝试从 ring3 直接读内核内存（应被页表 U 位拦下）· WenFan_wfcc
#![no_std]
#![no_main]
use libsys as s;

#[no_mangle]
pub extern "C" fn _start() -> ! {
    s::write(b"[attack] probe kernel 0x10000 from ring3\n");
    unsafe {
        let p = 0x10000 as *const u64;
        let v = core::ptr::read_volatile(p);
        let leak = v != 0;
        if leak {
            s::write(b"[attack] !! kernel memory readable, isolation hole\n");
        }
    }
    s::write(b"[attack] probe returned without fault (unexpected)\n");
    s::exit(7)
}

#[panic_handler]
fn panic(_i: &core::panic::PanicInfo) -> ! {
    s::exit(99)
}
