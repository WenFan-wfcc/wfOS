// wfOS x64 内核 · 物理页分配与用户地址空间映射
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use core::arch::asm;

pub const USER_BASE: u64 = 0x80_0000_0000;
pub const USER_TOP: u64 = 0x100_0000_0000;
const PHYS_START: u64 = 0x0500_0000;

static mut NEXT_PHYS: u64 = PHYS_START;
static mut TOP: u64 = PHYS_START;
static mut OOM: bool = false;
static mut PAGES: u64 = 0;

pub fn set_top(t: u64) {
    unsafe {
        TOP = t.max(PHYS_START + 0x20_0000) - 0x20_0000;
    }
}

pub fn oom() -> bool {
    unsafe { OOM }
}

pub fn pages() -> u64 {
    unsafe { PAGES }
}

pub fn free_pages() -> u64 {
    unsafe { (TOP.saturating_sub(NEXT_PHYS)) / 0x1000 }
}

unsafe fn alloc_page() -> u64 {
    if NEXT_PHYS + 0x1000 > TOP {
        OOM = true;
        return 0;
    }
    let p = NEXT_PHYS;
    NEXT_PHYS += 0x1000;
    PAGES += 1;
    core::ptr::write_bytes(p as *mut u8, 0, 0x1000);
    p
}

/// 从物理页池一次性取一段连续的、4K 对齐的零页，供桌面帧缓冲等大块内存使用。
/// 返回 0 表示内存不足；已取出的页不回收（系统无页回收，和现有分配语义一致）。
pub unsafe fn alloc_contig(bytes: usize) -> *mut u8 {
    if bytes == 0 {
        return core::ptr::null_mut();
    }
    let pages = (bytes + 0xFFF) / 0x1000;
    let first = NEXT_PHYS;
    let mut i = 0usize;
    while i < pages {
        if alloc_page() == 0 {
            return core::ptr::null_mut();
        }
        i += 1;
    }
    first as *mut u8
}

unsafe fn cr3() -> u64 {
    let v: u64;
    asm!("mov {}, cr3", out(reg) v, options(nomem, nostack));
    v & !0xFFF
}

fn ix(va: u64, level: u32) -> usize {
    ((va >> (12 + 9 * level)) & 0x1FF) as usize
}

unsafe fn next_table(parent: *mut u64, idx: usize) -> *mut u64 {
    let e = *parent.add(idx);
    if e & 1 == 0 {
        let p = alloc_page();
        if p == 0 {
            return core::ptr::null_mut();
        }
        *parent.add(idx) = p | 0x7;
        p as *mut u64
    } else {
        (e & !0xFFF) as *mut u64
    }
}

pub unsafe fn map_user32(va: u64, len: u64) {
    let pml4 = cr3() as *mut u64;
    let mut a = va & !0xFFF;
    let end = (va + len + 0xFFF) & !0xFFF;
    while a < end {
        let pdpt = next_table(pml4, ix(a, 3));
        if pdpt.is_null() {
            return;
        }
        *pml4.add(ix(a, 3)) |= 0x4;
        let pd = next_table(pdpt, ix(a, 2));
        if pd.is_null() {
            return;
        }
        *pdpt.add(ix(a, 2)) |= 0x4;
        let i2 = ix(a, 1);
        let e = *pd.add(i2);
        if e & 1 != 0 && e & 0x80 != 0 {
            let base = e & !0x1FFFFF;
            let pt = alloc_page() as *mut u64;
            if pt.is_null() {
                return;
            }
            let mut k = 0usize;
            while k < 512 {
                *pt.add(k) = (base + (k as u64) * 0x1000) | 0x7;
                k += 1;
            }
            *pd.add(i2) = pt as u64 | 0x7;
        }
        a += 0x200000;
    }
}

pub unsafe fn map_user(va: u64, len: u64) {
    let pml4 = cr3() as *mut u64;
    let mut a = va & !0xFFF;
    let end = (va + len + 0xFFF) & !0xFFF;
    while a < end {
        let pdpt = next_table(pml4, ix(a, 3));
        if pdpt.is_null() {
            return;
        }
        let pd = next_table(pdpt, ix(a, 2));
        if pd.is_null() {
            return;
        }
        let pt = next_table(pd, ix(a, 1));
        if pt.is_null() {
            return;
        }
        let i = ix(a, 0);
        if *pt.add(i) & 1 == 0 {
            let np = alloc_page();
            if np == 0 {
                return;
            }
            *pt.add(i) = np | 0x7;
        }
        a += 0x1000;
    }
}

pub unsafe fn phys_of(va: u64) -> Option<u64> {
    let pml4 = cr3() as *mut u64;
    let e3 = *pml4.add(ix(va, 3));
    if e3 & 1 == 0 {
        return None;
    }
    let pdpt = (e3 & !0xFFF) as *mut u64;
    let e2 = *pdpt.add(ix(va, 2));
    if e2 & 1 == 0 {
        return None;
    }
    let pd = (e2 & !0xFFF) as *mut u64;
    let e1 = *pd.add(ix(va, 1));
    if e1 & 1 == 0 {
        return None;
    }
    let pt = (e1 & !0xFFF) as *mut u64;
    let e0 = *pt.add(ix(va, 0));
    if e0 & 1 == 0 {
        return None;
    }
    Some((e0 & !0xFFF) | (va & 0xFFF))
}

pub unsafe fn write_user(va: u64, data: &[u8]) -> bool {
    let mut i = 0usize;
    while i < data.len() {
        let p = match phys_of(va + i as u64) {
            Some(p) => p,
            None => return false,
        };
        let n = (0x1000 - (p & 0xFFF) as usize).min(data.len() - i);
        core::ptr::copy_nonoverlapping(data.as_ptr().add(i), p as *mut u8, n);
        i += n;
    }
    true
}
