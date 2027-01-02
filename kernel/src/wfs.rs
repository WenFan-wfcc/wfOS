// wfOS x64 内核 · WFS1 只读访问（内存盘运行期在 0x2000000）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
pub const MAGIC: u32 = 0x3153_4657;
const BS: usize = 1024;
const INODE_SZ: usize = 128;
pub const DISK: usize = 0xC0_0000; // 上限保护；实际边界按卷头 blocks*BS
const BS_U: usize = BS;
const MAX_INO: u32 = 4096;

pub struct Wfs {
    base: usize,
}

impl Wfs {
    pub fn new(base: usize) -> Self {
        Wfs { base }
    }

    fn u16(&self, off: usize) -> u16 {
        unsafe { core::ptr::read_unaligned((self.base + off) as *const u16) }
    }

    fn u32(&self, off: usize) -> u32 {
        unsafe { core::ptr::read_unaligned((self.base + off) as *const u32) }
    }

    pub fn valid(&self) -> bool {
        self.u32(0) == MAGIC
    }

    pub fn inode_table(&self) -> usize {
        self.u32(16) as usize * BS
    }

    fn disk_lim(&self) -> usize {
        let b = self.u32(8) as usize;
        let lim = b.saturating_mul(BS_U);
        if lim == 0 || lim > DISK { DISK } else { lim }
    }

    fn inode(&self, ino: u32) -> (u16, u32, [u32; 30]) {
        let mut blks = [0u32; 30];
        if ino == 0 || ino > MAX_INO {
            return (0, 0, blks);
        }
        let o = self.inode_table() + (ino as usize - 1) * INODE_SZ;
        if o + INODE_SZ > self.disk_lim() {
            return (0, 0, blks);
        }
        let typ = self.u16(o);
        let size = self.u32(o + 4);
        for (i, b) in blks.iter_mut().enumerate() {
            *b = self.u32(o + 8 + i * 4);
        }
        (typ, size, blks)
    }

    pub fn find(&self, name: &str) -> Option<u32> {
        let (_, size, blks) = self.inode(1);
        let n = size as usize / 32;
        for e in 0..n {
            let o = (blks[e / 32] as usize) * BS + (e % 32) * 32;
            let ino = self.u32(o);
            if ino == 0 {
                continue;
            }
            let nlen = (self.u16(o + 6) as usize).min(56);
            let nm = unsafe { core::slice::from_raw_parts((self.base + o + 8) as *const u8, nlen) };
            if nm == name.as_bytes() {
                return Some(ino);
            }
        }
        None
    }

    pub fn read(&self, ino: u32, dst: *mut u8, cap: usize) -> usize {
        let (typ, size, blks) = self.inode(ino);
        let size = (size as usize).min(cap);
        let lim = self.disk_lim();
        let mut done = 0usize;
        if typ == 2 {
            let first = blks[0] as usize;
            let nb = blks[1] as usize;
            let maxbytes = nb.saturating_mul(BS);
            let size = size.min(maxbytes);
            while done < size {
                let blk = first + done / BS;
                let src = blk * BS + (done % BS);
                let n = (BS - (done % BS)).min(size - done);
                if src + n > lim {
                    break;
                }
                unsafe {
                    core::ptr::copy_nonoverlapping((self.base + src) as *const u8, dst.add(done), n);
                }
                done += n;
            }
            return done;
        }
        while done < size {
            let b = done / BS;
            if b >= blks.len() {
                break;
            }
            let src = (blks[b] as usize) * BS + (done % BS);
            let n = (BS - (done % BS)).min(size - done);
            if src + n > lim {
                break;
            }
            unsafe {
                core::ptr::copy_nonoverlapping((self.base + src) as *const u8, dst.add(done), n);
            }
            done += n;
        }
        done
    }

    pub fn list<F: FnMut(u32, &[u8])>(&self, mut f: F) {
        let (_, size, blks) = self.inode(1);
        for e in 0..(size as usize / 32) {
            let o = (blks[e / 32] as usize) * BS + (e % 32) * 32;
            let ino = self.u32(o);
            if ino == 0 {
                continue;
            }
            let nlen = (self.u16(o + 6) as usize).min(56);
            let nm = unsafe { core::slice::from_raw_parts((self.base + o + 8) as *const u8, nlen) };
            f(ino, nm);
        }
    }
    // ---- 可写扩展（仅内存盘；配置盘持久化由 persist 负责）----
    fn w16(&self, off: usize, v: u16) {
        unsafe { core::ptr::write_unaligned((self.base + off) as *mut u16, v); }
    }
    fn w32(&self, off: usize, v: u32) {
        unsafe { core::ptr::write_unaligned((self.base + off) as *mut u32, v); }
    }
    fn blocks(&self) -> usize {
        (self.u32(8) as usize).min(DISK / BS)
    }
    fn data_start(&self) -> usize {
        self.u32(20) as usize
    }
    fn blk_used(&self, b: usize) -> bool {
        let o = self.base + 2 * BS + (b >> 3);
        unsafe { (core::ptr::read_unaligned(o as *const u8) >> (b & 7)) & 1 != 0 }
    }
    fn set_blk(&self, b: usize, used: bool) {
        let o = (self.base + 2 * BS + (b >> 3)) as *mut u8;
        unsafe {
            let v = core::ptr::read_unaligned(o);
            let nv = if used { v | (1 << (b & 7)) } else { v & !(1 << (b & 7)) };
            core::ptr::write_unaligned(o, nv);
        }
    }
    fn free_count(&self) -> usize { self.u32(0x1C) as usize }
    fn set_free_count(&self, n: usize) { self.w32(0x1C, n as u32); }
    fn sync_meta(&self) {
        let mut sum = 0u32;
        let mut i = 0usize;
        while i < 0x4C {
            sum = sum.wrapping_add(unsafe { core::ptr::read_unaligned((self.base + i) as *const u8) as u32 });
            i += 1;
        }
        self.w32(0x4C, sum);
    }
    fn alloc_block(&self) -> Option<usize> {
        let mut b = self.data_start();
        let n = self.blocks();
        while b < n {
            if !self.blk_used(b) {
                self.set_blk(b, true);
                let fc = self.free_count();
                if fc > 0 { self.set_free_count(fc - 1); }
                return Some(b);
            }
            b += 1;
        }
        None
    }
    fn alloc_contig(&self, nb: usize) -> Option<usize> {
        if nb == 0 { return Some(0); }
        let n = self.blocks();
        let mut start = self.data_start();
        while start + nb <= n {
            let mut ok = true;
            let mut k = 0usize;
            while k < nb {
                if self.blk_used(start + k) { ok = false; break; }
                k += 1;
            }
            if ok {
                k = 0;
                while k < nb { self.set_blk(start + k, true); k += 1; }
                let fc = self.free_count();
                self.set_free_count(fc.saturating_sub(nb));
                return Some(start);
            }
            start += 1;
        }
        None
    }
    fn free_block(&self, b: usize) {
        if b >= self.data_start() && b < self.blocks() && self.blk_used(b) {
            self.set_blk(b, false);
            self.set_free_count(self.free_count() + 1);
        }
    }
    fn free_inode_blocks(&self, ino: u32) {
        let (typ, _size, blks) = self.inode(ino);
        if typ == 2 {
            let first = blks[0] as usize;
            let nb = blks[1] as usize;
            let mut k = 0usize;
            while k < nb { self.free_block(first + k); k += 1; }
        } else if typ == 1 {
            let mut k = 0usize;
            while k < blks.len() {
                if blks[k] != 0 { self.free_block(blks[k] as usize); }
                k += 1;
            }
        }
    }
    fn dir_entry_off(&self, idx: usize) -> Option<usize> {
        let (_, size, blks) = self.inode(1);
        if idx * 32 + 32 > size as usize || blks[0] == 0 { return None; }
        Some((blks[0] as usize) * BS + idx * 32)
    }

    /// 创建或覆盖内存盘内文件（type=1 ≤30KB，>30KB type=2 连续区）。不持久化到配置盘。
    pub fn create(&self, name: &str, data: &[u8]) -> bool {
        let nb_name = name.as_bytes().len();
        if nb_name == 0 || nb_name > 24 || data.len() > 30 * BS && data.len() > 400 * BS { return false; }
        let nb = (data.len() + BS - 1) / BS;
        if nb > 30 {
            // type=2 需连续块
        }
        // 查找已有文件或空闲 inode
        let mut ino = 0u32;
        let mut dir_slot = usize::MAX;
        let (_, rsize, rblks) = self.inode(1);
        if rblks[0] == 0 { return false; }
        let nent = (rsize as usize) / 32;
        let mut i = 0usize;
        while i < nent {
            let o = self.dir_entry_off(i).unwrap_or(0);
            let e_ino = self.u32(o);
            if e_ino != 0 {
                let nl = (self.u16(o + 6) as usize).min(24);
                let nm = unsafe { core::slice::from_raw_parts((self.base + o + 8) as *const u8, nl) };
                if nm == name.as_bytes() { ino = e_ino; dir_slot = i; break; }
            } else if dir_slot == usize::MAX {
                dir_slot = i;
            }
            i += 1;
        }
        if ino == 0 {
            if dir_slot == usize::MAX { return false; }
            let mut cand = 2u32;
            while cand < 64 {
                let (typ, sz, _) = self.inode(cand);
                if typ == 0 && sz == 0 { ino = cand; break; }
                cand += 1;
            }
            if ino == 0 { return false; }
        } else {
            self.free_inode_blocks(ino);
        }
        // 分配 blocks
        let mut blks = [0u32; 30];
        let mut first = 0usize;
        if nb > 0 {
            if nb <= 30 {
                let mut k = 0usize;
                while k < nb {
                    match self.alloc_block() {
                        Some(b) => { blks[k] = b as u32; k += 1; }
                        None => return false,
                    }
                }
            } else {
                match self.alloc_contig(nb) {
                    Some(b) => { first = b; blks[0] = b as u32; blks[1] = nb as u32; }
                    None => return false,
                }
            }
        }
        // 写数据
        if nb > 0 {
            let mut off = 0usize;
            let mut k = 0usize;
            while off < data.len() {
                let b = if nb <= 30 { blks[k] as usize } else { first + k };
                let n = (data.len() - off).min(BS);
                unsafe {
                    core::ptr::copy_nonoverlapping(data.as_ptr().add(off), (self.base + b * BS) as *mut u8, n);
                    if n < BS {
                        core::ptr::write_bytes((self.base + b * BS + n) as *mut u8, 0, BS - n);
                    }
                }
                off += n;
                k += 1;
            }
        }
        // 写 inode
        let o = self.inode_table() + (ino as usize - 1) * INODE_SZ;
        self.w16(o, if nb > 30 { 2 } else { 1 });
        self.w32(o + 4, data.len() as u32);
        let mut k = 0usize;
        while k < 30 {
            self.w32(o + 8 + k * 4, if nb > 30 { if k == 0 { blks[0] } else if k == 1 { blks[1] } else { 0 } } else { blks[k] });
            k += 1;
        }
        // 写目录项
        let doff = self.dir_entry_off(dir_slot).unwrap_or(0);
        if doff == 0 { return false; }
        self.w32(doff, ino);
        self.w16(doff + 4, 1);
        self.w16(doff + 6, nb_name as u16);
        let mut j = 0usize;
        while j < 24 {
            let v = if j < nb_name { name.as_bytes()[j] } else { 0 };
            unsafe { core::ptr::write_unaligned((self.base + doff + 8 + j) as *mut u8, v); }
            j += 1;
        }
        if dir_slot >= nent {
            self.w32(self.inode_table() + 4, (rsize + 32) as u32);
        }
        self.sync_meta();
        true
    }

    pub fn remove(&self, name: &str) -> bool {
        let (_, rsize, rblks) = self.inode(1);
        if rblks[0] == 0 { return false; }
        let nent = (rsize as usize) / 32;
        let mut i = 0usize;
        while i < nent {
            let o = self.dir_entry_off(i).unwrap_or(0);
            let e_ino = self.u32(o);
            if e_ino != 0 {
                let nl = (self.u16(o + 6) as usize).min(24);
                let nm = unsafe { core::slice::from_raw_parts((self.base + o + 8) as *const u8, nl) };
                if nm == name.as_bytes() {
                    self.free_inode_blocks(e_ino);
                    let io = self.inode_table() + (e_ino as usize - 1) * INODE_SZ;
                    let mut k = 0usize;
                    while k < INODE_SZ {
                        unsafe { core::ptr::write_unaligned((self.base + io + k) as *mut u8, 0); }
                        k += 1;
                    }
                    let mut k = 0usize;
                    while k < 32 {
                        unsafe { core::ptr::write_unaligned((self.base + o + k) as *mut u8, 0); }
                        k += 1;
                    }
                    self.sync_meta();
                    return true;
                }
            }
            i += 1;
        }
        false
    }

    pub fn write_selftest(&self) -> (u32, u32) {
        let mut pass = 0u32;
        let mut fail = 0u32;
        let name = "wtest.txt";
        let data = b"wfOS WFS writable test 2027-01-02\n";
        if self.create(name, data) { pass += 1; } else { fail += 1; }
        let mut ok = false;
        if let Some(ino) = self.find(name) {
            let (typ, size, _) = self.inode(ino);
            if typ == 1 && size as usize == data.len() {
                let mut buf = [0u8; 64];
                let n = self.read(ino, buf.as_mut_ptr(), buf.len());
                if n == data.len() && &buf[..n] == &data[..] { ok = true; }
            }
        }
        if ok { pass += 1; } else { fail += 1; }
        if self.remove(name) && self.find(name).is_none() { pass += 1; } else { fail += 1; }
        (pass, fail)
    }

}
