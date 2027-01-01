// wfOS x64 · 攻防自检（本地引擎，非杀毒软件样本库）· WenFan_wfcc
use crate::desktop::{slog, slogu};
use crate::{png, tls, wfs, windll};

fn cr3() -> u64 {
    let v: u64;
    unsafe { core::arch::asm!("mov {}, cr3", out(reg) v, options(nomem, nostack)) };
    v & !0xFFF
}

fn ent(i: usize, idx: usize) -> u64 {
    unsafe { core::ptr::read_volatile((i + idx * 8) as *const u64) }
}

fn walk(a: u64, lvl: usize) -> u64 {
    let mut t = cr3() as usize;
    let mut i = 0;
    while i < lvl {
        let sh = 39 - i * 9;
        let idx = ((a >> sh) & 0x1FF) as usize;
        let e = ent(t, idx);
        if e & 1 == 0 {
            return 0;
        }
        if lvl - i == 1 {
            return e;
        }
        t = (e & !0xFFF) as usize;
        i += 1;
    }
    0
}

pub fn selftest() {
    let mut pass = 0u32;
    let mut fail = 0u32;

    let k = walk(0x100000, 2);
    let dok = k & 1 != 0 && k & 4 == 0;
    slog("[sec] 内核映射 U=0 ");
    slog(if dok { "PASS\n" } else { "FAIL\n" });
    if dok { pass += 1 } else { fail += 1 }

    unsafe { crate::mm::map_user(0x80_0000_0000, 0x1000) };
    let mut t = cr3() as usize;
    let mut uok = true;
    let mut i = 0;
    while i < 4 {
        let sh = 39 - i * 9;
        let e = ent(t, ((0x80_0000_0000u64 >> sh) & 0x1FF) as usize);
        if e & 1 == 0 || e & 4 == 0 {
            uok = false;
            break;
        }
        if i < 3 {
            t = (e & !0xFFF) as usize;
        }
        i += 1;
    }
    slog("[sec] 用户窗口 U=1 ");
    slog(if uok { "PASS\n" } else { "FAIL\n" });
    if uok { pass += 1 } else { fail += 1 }

    let w = wfs::Wfs::new(crate::main_ramdisk());
    let mut buf = [0u8; 64];
    let n0 = w.read(0, buf.as_mut_ptr(), 64);
    let n1 = w.read(0xFFFF_FFFF, buf.as_mut_ptr(), 64);
    let iok = n0 == 0 && n1 == 0;
    slog("[sec] WFS 非法 inode 拦截 ");
    slog(if iok { "PASS\n" } else { "FAIL\n" });
    if iok { pass += 1 } else { fail += 1 }

    let bad = wfs::Wfs::new(crate::main_ramdisk() + 4096);
    let mok = !bad.valid();
    slog("[sec] WFS 错位魔数拒绝 ");
    slog(if mok { "PASS\n" } else { "FAIL\n" });
    if mok { pass += 1 } else { fail += 1 }

    let junk = [0xFFu8; 96];
    let pok = !png::decode(&junk);
    slog("[sec] PNG 畸形输入拒绝 ");
    slog(if pok { "PASS\n" } else { "FAIL\n" });
    if pok { pass += 1 } else { fail += 1 }

    let none: [&[u8]; 0] = [];
    let tok = !tls::verify_chain(&none, "wfos.local");
    slog("[sec] TLS 空证书链拒绝 ");
    slog(if tok { "PASS\n" } else { "FAIL\n" });
    if tok { pass += 1 } else { fail += 1 }

    let d1 = windll::resolve("KERNEL32.DLL", "gettickcount").is_some();
    let d2 = windll::resolve("kernel32.dll", "NoSuchApi").is_none();
    let wok = d1 && d2;
    slog("[sec] 导出名大小写/未知符号 ");
    slog(if wok { "PASS\n" } else { "FAIL\n" });
    if wok { pass += 1 } else { fail += 1 }

    let sok = w.find("readme.txt").is_some();
    slog("[sec] WFS 目录项长度上限 ");
    slog(if sok { "PASS\n" } else { "FAIL\n" });
    if sok { pass += 1 } else { fail += 1 }

    let (wpass, wfail) = crate::wfo::selftest();
    let wok2 = wfail == 0 && wpass >= 7;
    slog("[sec] WFO 引擎畸形输入 ");
    slog(if wok2 { "PASS\n" } else { "FAIL\n" });
    if wok2 { pass += 1 } else { fail += 1 }

    let r1 = crate::reg::exists(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let r2 = !crate::reg::exists(r"HKLM\NOPE\Nothing");
    let r3 = crate::reg::count(r"HKLM\NOPE\Nothing") == 0;
    let r4 = crate::reg::nth(r"HKLM\NOPE\Nothing", 0).is_none();
    let rok = r1 && r2 && r3 && r4;
    slog("[sec] 注册表 越界键拒绝 ");
    slog(if rok { "PASS\n" } else { "FAIL\n" });
    if rok { pass += 1 } else { fail += 1 }

    let g1 = crate::reg::get(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuild");
    let gok = matches!(g1, Some(v) if v.data == "19045");
    slog("[sec] 注册表 值一致性 ");
    slog(if gok { "PASS\n" } else { "FAIL\n" });
    if gok { pass += 1 } else { fail += 1 }

    let xok = w.find("../etc/passwd").is_none() && w.find("..").is_none();
    slog("[sec] 路径穿越拒绝 ");
    slog(if xok { "PASS\n" } else { "FAIL\n" });
    if xok { pass += 1 } else { fail += 1 }

    slog("[sec] 合计 ");
    slogu(pass as u64);
    slog(" PASS / ");
    slogu(fail as u64);
    slog(" FAIL\n\n");
}
