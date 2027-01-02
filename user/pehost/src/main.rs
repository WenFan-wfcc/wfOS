// wfOS x64 · PE 兼容层宿主（ring3）：识别 PE32/PE32+，进程内加载 PE32+ 并接管导入表
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
#![no_std]
#![no_main]
use libsys as s;

static mut BUF: [u8; 0x400000] = [0; 0x400000];

fn rd16(p: *const u8, o: usize) -> u16 {
    unsafe { core::ptr::read_unaligned(p.add(o) as *const u16) }
}
fn rd32(p: *const u8, o: usize) -> u32 {
    unsafe { core::ptr::read_unaligned(p.add(o) as *const u32) }
}
fn rd64(p: *const u8, o: usize) -> u64 {
    unsafe { core::ptr::read_unaligned(p.add(o) as *const u64) }
}

fn out(t: &str) {
    s::write(t.as_bytes());
}

fn out_raw(t: &[u8]) {
    s::write(t);
}

fn out_hex(mut v: u64) {
    let mut b = [0u8; 16];
    for i in (0..16).rev() {
        let d = (v & 0xF) as u8;
        b[i] = if d < 10 { b'0' + d } else { b'a' + d - 10 };
        v >>= 4;
    }
    out_raw(&b);
}

fn out_num(mut v: u64) {
    let mut b = [0u8; 20];
    let mut i = 20;
    if v == 0 {
        out("0");
        return;
    }
    while v > 0 {
        i -= 1;
        b[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    out_raw(&b[i..]);
}

// ---- Win64/Win32 导入 shim ----
unsafe extern "win64" fn shim_get_std_handle(_h: u64) -> u64 {
    1
}
unsafe extern "win64" fn shim_write_file(_h: u64, buf: u64, len: u64, written: *mut u64, _ov: u64) -> u64 {
    s::write_raw(buf as *const u8, len as usize);
    if !written.is_null() {
        *written = len;
    }
    len
}
unsafe extern "win64" fn shim_exit_process(code: u64) -> ! {
    out("[pehost] PE 调用 ExitProcess\n");
    s::exit(code)
}
unsafe extern "win64" fn shim_get_tick_count() -> u64 {
    1000
}
unsafe extern "win64" fn shim_sleep(_ms: u64) {}
unsafe extern "win64" fn shim_virtual_alloc(_addr: u64, size: u64, _typ: u64, _prot: u64) -> u64 {
    static mut POOL: u64 = 0x8001000000;
    let p = unsafe { POOL };
    s::map(p, (size + 0xFFF) & !0xFFF);
    unsafe { POOL += (size + 0xFFFF) & !0xFFFF };
    p
}
unsafe extern "win64" fn shim_virtual_free(_addr: u64, _size: u64, _typ: u64) -> u64 {
    1
}
unsafe extern "win64" fn shim_get_module_handle(_name: u64) -> u64 {
    0x8000000000
}
unsafe extern "win64" fn shim_load_library(_name: u64) -> u64 {
    0
}
unsafe extern "win64" fn shim_message_box(_hwnd: u64, text: u64, cap: u64, _typ: u64) -> u64 {
    out("[pehost] MessageBoxA: ");
    out_raw(cstr(text as *const u8));
    out(" / ");
    out_raw(cstr(cap as *const u8));
    out("\n");
    1
}

fn cstr(p: *const u8) -> &'static [u8] {
    let mut n = 0usize;
    unsafe {
        while *p.add(n) != 0 && n < 256 {
            n += 1;
        }
        core::slice::from_raw_parts(p, n)
    }
}

fn resolve(name: &[u8]) -> Option<u64> {
    let f: usize = match name {
        b"GetStdHandle" => shim_get_std_handle as usize,
        b"WriteFile" => shim_write_file as usize,
        b"ExitProcess" => shim_exit_process as usize,
        b"GetTickCount" => shim_get_tick_count as usize,
        b"Sleep" => shim_sleep as usize,
        b"VirtualAlloc" => shim_virtual_alloc as usize,
        b"VirtualFree" => shim_virtual_free as usize,
        b"GetModuleHandleA" => shim_get_module_handle as usize,
        b"LoadLibraryA" => shim_load_library as usize,
        b"MessageBoxA" => shim_message_box as usize,
        _ => return None,
    };
    Some(f as u64)
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    out("[pehost] wfOS Win32/Win64 兼容层 (c) 2026 WenFan_wfcc\n");
    let mut t = [0u8; 32];
    let tn = s::compat_target(&mut t);
    if tn > 4 && t[0] != 0 {
        let name = unsafe { core::str::from_utf8_unchecked(&t[..tn]) };
        out("[pehost] 目标程序 ");
        out(name);
        out("\n");
        run(name);
    } else {
        run("demo32.exe");
        out("[pehost] 32 位演示完成，接着跑 64 位\n");
        run("demo.exe");
    }
    s::exit(0)
}

fn run(name: &str) {
    let buf = unsafe { &mut *(&raw mut BUF) };
    let n = s::get_file(name, buf);
    out("[pehost] 读取 ");
    out(name);
    if n < 0 {
        out(" 失败\n");
        return;
    }
    out(" ");
    out_num(n as u64);
    out(" 字节\n");
    let data = unsafe { core::slice::from_raw_parts((&raw const BUF) as *const u8, n as usize) };
    load(data)
}

fn load(data: &[u8]) {
    let p = data.as_ptr();
    if data.len() < 0x40 || rd16(p, 0) != 0x5A4D {
        out("[pehost] 不是 MZ 文件\n");
        s::exit(3)
    }
    let lfanew = rd32(p, 0x3C) as usize;
    if rd32(p, lfanew) != 0x0000_4550 {
        out("[pehost] 缺少 PE 签名\n");
        s::exit(3)
    }
    let machine = rd16(p, lfanew + 4);
    let nsec = rd16(p, lfanew + 6) as usize;
    let optsz = rd16(p, lfanew + 20) as usize;
    let opt = lfanew + 24;
    let magic = rd16(p, opt);
    out("[pehost] machine=0x");
    out_hex(machine as u64);
    out(" sections=");
    out_num(nsec as u64);
    out("\n");
    if magic == 0x10B {
        load_pe32(p, opt, nsec, data.len());
        return;
    }
    if magic != 0x20B {
        out("[pehost] 未知可选头 magic\n");
        s::exit(3)
    }
    let entry_rva = rd32(p, opt + 16) as u64;
    let image_base = rd64(p, opt + 24);
    let size_image = rd32(p, opt + 56) as u64;
    let size_hdrs = rd32(p, opt + 60) as usize;
    out("[pehost] PE32+：image_base=0x");
    out_hex(image_base);
    out(" size=0x");
    out_hex(size_image);
    out(" entry=+0x");
    out_hex(entry_rva);
    out("\n");
    if image_base & !0xFFF != image_base {
        out("[pehost] 镜像基址未 4K 对齐，暂不支持\n");
        s::exit(3)
    }
    s::map(image_base, size_image);
    unsafe {
        let hdr = size_hdrs.min(data.len());
        core::ptr::copy_nonoverlapping(p, image_base as *mut u8, hdr);
    }
    for i in 0..nsec {
        let sh = opt + optsz + i * 40;
        let vsize = rd32(p, sh + 8) as u64;
        let va = rd32(p, sh + 12) as u64;
        let rawsz = rd32(p, sh + 16) as usize;
        let rawptr = rd32(p, sh + 20) as usize;
        if rawsz == 0 || va == 0 {
            continue;
        }
        if rawptr + rawsz > data.len() {
            out("[pehost] 节表越界\n");
            s::exit(3)
        }
        unsafe {
            core::ptr::copy_nonoverlapping(p.add(rawptr), (image_base + va) as *mut u8, rawsz);
        }
        out("[pehost]  节 va=0x");
        out_hex(va);
        out(" vsize=0x");
        out_hex(vsize);
        out(" raw=0x");
        out_hex(rawsz as u64);
        out("\n");
    }
    fix_imports(p, image_base, opt);
    let reloc_rva = rd32(p, opt + 160) as u64;
    let reloc_size = rd32(p, opt + 164) as u64;
    if reloc_size > 0 {
        out("[pehost]  有重定位表（基址与首选一致，增量 0，无需改写）\n");
        let _ = reloc_rva;
    }
    out("[pehost] 跳转到 PE 入口 …\n");
    let entry: unsafe extern "win64" fn() = unsafe { core::mem::transmute(image_base + entry_rva) };
    unsafe { entry() };
    out("[pehost] PE 入口已返回\n");
}

const THUNK_BASE: u64 = 0x0050_0000;
const STACK32_TOP: u64 = 0x0030_0000;

fn stub(id: u32, nargs: u16) -> [u8; 24] {
    let mut b = [0u8; 24];
    b[0] = 0xB8;
    b[1..5].copy_from_slice(&id.to_le_bytes());
    b[5..11].copy_from_slice(&[0x8B, 0x4C, 0x24, 0x04, 0x8B, 0x54]);
    b[11..13].copy_from_slice(&[0x24, 0x08]);
    b[13..19].copy_from_slice(&[0x8B, 0x74, 0x24, 0x0C, 0x8B, 0x7C]);
    b[19..21].copy_from_slice(&[0x24, 0x10]);
    b[21] = 0xCD;
    b[22] = 0x40;
    let _ = nargs;
    b
}

fn win32_id(nm: &[u8]) -> (u32, u16) {
    if nm == b"WriteFile" {
        (1, 5)
    } else if nm == b"ExitProcess" {
        (2, 1)
    } else if nm == b"GetStdHandle" {
        (3, 1)
    } else if nm == b"GetTickCount" {
        (4, 0)
    } else {
        (0, 4)
    }
}

fn load_pe32(p: *const u8, opt: usize, nsec: usize, flen: usize) {
    let entry_rva = rd32(p, opt + 16) as u64;
    let image_base = rd32(p, opt + 28) as u64;
    let size_image = rd32(p, opt + 56) as u64;
    let size_hdrs = rd32(p, opt + 60) as usize;
    out("[pehost] PE32：image_base=0x");
    out_hex(image_base);
    out(" size=0x");
    out_hex(size_image);
    out(" entry=+0x");
    out_hex(entry_rva);
    out("\n");
    if image_base < 0x30_0000 || image_base + size_image > 0x00F0_0000 {
        out("[pehost] 32 位镜像地址超出低端兼容区，暂不支持\n");
        s::exit(4)
    }
    s::map32(image_base, size_image);
    s::map32(THUNK_BASE, 0x1_0000);
    s::map32(STACK32_TOP - 0x2_0000, 0x2_0000);
    unsafe {
        let hdr = size_hdrs.min(flen);
        core::ptr::copy_nonoverlapping(p, image_base as *mut u8, hdr);
    }
    let mut i = 0;
    while i < nsec {
        let sh = opt + 224 + i * 40;
        let va = rd32(p, sh + 12) as u64;
        let rawsz = rd32(p, sh + 16) as usize;
        let rawptr = rd32(p, sh + 20) as usize;
        if rawsz != 0 && va != 0 && rawptr + rawsz <= flen {
            unsafe {
                core::ptr::copy_nonoverlapping(p.add(rawptr), (image_base + va) as *mut u8, rawsz);
            }
            out("[pehost]  节 va=0x");
            out_hex(va);
            out(" raw=0x");
            out_hex(rawsz as u64);
            out("\n");
        }
        i += 1;
    }
    let dir = opt + 104;
    let rva = rd32(p, dir) as u64;
    let mut thunk_ptr = THUNK_BASE;
    let mut slot = 0u32;
    if rva != 0 {
        let mut d = (image_base + rva) as *const u8;
        let mut idx = 0usize;
        loop {
            let name_rva = unsafe { core::ptr::read_unaligned(d.add(12) as *const u32) } as u64;
            let ft = unsafe { core::ptr::read_unaligned(d.add(16) as *const u32) } as u64;
            let oft = unsafe { core::ptr::read_unaligned(d as *const u32) } as u64;
            if name_rva == 0 && ft == 0 && oft == 0 {
                break;
            }
            out("[pehost]  导入模块: ");
            out_raw(cstr((image_base + name_rva) as *const u8));
            out("\n");
            let t = if oft != 0 { oft } else { ft };
            let mut k = 0u32;
            loop {
                let val = unsafe {
                    core::ptr::read_unaligned((image_base + t + (k as u64) * 4) as *const u32)
                } as u64;
                if val == 0 {
                    break;
                }
                if val & 0x8000_0000 != 0 {
                    out("[pehost]    (按序号导入 ");
                    out_num(val & 0xFFFF);
                    out(") -> 未实现\n");
                    k += 1;
                    continue;
                }
                let nm = cstr((image_base + val + 2) as *const u8);
                let (id, nargs) = win32_id(nm);
                out("[pehost]    ");
                out_raw(nm);
                if id == 0 {
                    out(" -> 未实现\n");
                } else {
                    out(" -> 32 位桩\n");
                    unsafe {
                        core::ptr::write_bytes(thunk_ptr as *mut u8, 0, 24);
                        core::ptr::copy_nonoverlapping(stub(id, nargs).as_ptr(), thunk_ptr as *mut u8, 23);
                        let ret_off = thunk_ptr + 23;
                        *(ret_off as *mut u8) = 0xC2;
                        *((ret_off + 1) as *mut u16) = nargs * 4;
                        core::ptr::write_unaligned((image_base + ft + (k as u64) * 4) as *mut u32, thunk_ptr as u32);
                    }
                    thunk_ptr += 32;
                    slot += 1;
                }
                k += 1;
            }
            idx += 1;
            d = unsafe { d.add(20) };
            if idx > 8 {
                break;
            }
        }
    }
    let _ = slot;
    out("[pehost] 切换到 32 位兼容模式运行 PE32 …\n");
    let r = s::run32(image_base + entry_rva, STACK32_TOP - 0x100);
    out("[pehost] PE32 退出，返回码 ");
    out_num(r);
    out("\n");
}

fn fix_imports(p: *const u8, base: u64, opt: usize) {
    let dir = opt + 120;
    let rva = rd32(p, dir) as u64;
    let size = rd32(p, dir + 4) as u64;
    if rva == 0 || size == 0 {
        out("[pehost]  无导入表\n");
        return;
    }
    let mut d = (base + rva) as *const u8;
    let mut idx = 0usize;
    loop {
        let name_rva = (unsafe { core::ptr::read_unaligned(d.add(12) as *const u32) }) as u64;
        let ft = (unsafe { core::ptr::read_unaligned(d.add(16) as *const u32) }) as u64;
        let oft = (unsafe { core::ptr::read_unaligned(d as *const u32) }) as u64;
        if name_rva == 0 && ft == 0 && oft == 0 {
            break;
        }
        out("[pehost]  导入模块: ");
        out_raw(cstr((base + name_rva) as *const u8));
        out("\n");
        let thunk_rva = if oft != 0 { oft } else { ft };
        let mut k = 0usize;
        loop {
            let cell = (base + thunk_rva + (k as u64) * 8) as *const u64;
            let val = unsafe { core::ptr::read_unaligned(cell) };
            if val == 0 {
                break;
            }
            if val & 0x8000_0000_0000_0000 != 0 {
                out("[pehost]    (按序号导入，跳过)\n");
                k += 1;
                continue;
            }
            let nm = cstr((base + val + 2) as *const u8);
            out("[pehost]    ");
            out_raw(nm);
            match resolve(nm) {
                Some(f) => {
                    unsafe {
                        core::ptr::write_unaligned((base + ft + (k as u64) * 8) as *mut u64, f);
                    }
                    out(" -> shim\n");
                }
                None => {
                    out(" -> 未实现（填 0）\n");
                    unsafe {
                        core::ptr::write_unaligned((base + ft + (k as u64) * 8) as *mut u64, 0);
                    }
                }
            }
            k += 1;
        }
        idx += 1;
        d = unsafe { d.add(20) };
        if idx > 8 {
            break;
        }
    }
}

#[panic_handler]
fn panic(_i: &core::panic::PanicInfo) -> ! {
    s::write(b"[user] panic\n");
    s::exit(99)
}
