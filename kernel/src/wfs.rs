// wfOS x64 内核 · WFS1 只读访问（内存盘在 0x80000）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
pub const MAGIC: u32 = 0x3153_4657;
const BS: usize = 1024;
const INODE_SZ: usize = 128;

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

    fn inode(&self, ino: u32) -> (u16, u32, [u32; 30]) {
        let o = self.inode_table() + (ino as usize - 1) * INODE_SZ;
        let typ = self.u16(o);
        let size = self.u32(o + 4);
        let mut blks = [0u32; 30];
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
            let nlen = self.u16(o + 6) as usize;
            let nm = unsafe { core::slice::from_raw_parts((self.base + o + 8) as *const u8, nlen) };
            if nm == name.as_bytes() {
                return Some(ino);
            }
        }
        None
    }

    pub fn read(&self, ino: u32, dst: *mut u8, cap: usize) -> usize {
        let (_, size, blks) = self.inode(ino);
        let size = (size as usize).min(cap);
        let mut done = 0usize;
        while done < size {
            let b = done / BS;
            if b >= blks.len() {
                break;
            }
            let src = (blks[b] as usize) * BS + (done % BS);
            let n = (BS - (done % BS)).min(size - done);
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
            let nlen = self.u16(o + 6) as usize;
            let nm = unsafe { core::slice::from_raw_parts((self.base + o + 8) as *const u8, nlen) };
            f(ino, nm);
        }
    }
}
