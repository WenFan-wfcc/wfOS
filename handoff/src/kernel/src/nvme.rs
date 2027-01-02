// wfOS x64 · NVMe 驱动（PCIe 控制器 + Admin 队列 + I/O 队列 + 单扇区读写）
// 仅支持 512 字节逻辑块、单控制器、同步轮询、物理连续队列；不支持多队列/中断/PRP 列表/4K LBA/命名空间管理。
use crate::ata::{Disk, Kind};
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{fence, Ordering};

fn outl(p: u16, v: u32) {
    unsafe { core::arch::asm!("out dx, eax", in("dx") p, in("eax") v, options(nostack, preserves_flags)) }
}
fn inl(p: u16) -> u32 {
    let v: u32;
    unsafe { core::arch::asm!("in eax, dx", in("dx") p, out("eax") v, options(nostack, preserves_flags)) }
    v
}
fn pr(bus: u32, dev: u32, f: u32, off: u32) -> u32 {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (f << 8) | (off & 0xFC);
    unsafe {
        outl(0xCF8, a);
        inl(0xCFC)
    }
}
fn pw(bus: u32, dev: u32, f: u32, off: u32, v: u32) {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (f << 8) | (off & 0xFC);
    unsafe {
        outl(0xCF8, a);
        outl(0xCFC, v);
    }
}

fn mmio_r32(a: u32) -> u32 {
    unsafe { read_volatile(a as *const u32) }
}
fn mmio_w32(a: u32, v: u32) {
    unsafe { write_volatile(a as *mut u32, v) }
}
fn mmio_r64(a: u32) -> u64 {
    unsafe { read_volatile(a as *const u64) }
}

#[repr(align(4096))]
struct P4k([u8; 4096]);
static mut ASQ: P4k = P4k([0; 4096]);
static mut ACQ: P4k = P4k([0; 4096]);
static mut IOSQ: P4k = P4k([0; 4096]);
static mut IOCQ: P4k = P4k([0; 4096]);
static mut IDENT: P4k = P4k([0; 4096]);
static mut BUF: P4k = P4k([0; 4096]);

static mut INITED: bool = false;
static mut BASE: u32 = 0;
static mut DSTRD: u32 = 0;
static mut QSIZE: u32 = 64;
static mut ADM_TAIL: u32 = 0;
static mut ADM_HEAD: u32 = 0;
static mut ADM_PHASE: u8 = 1;
static mut IO_TAIL: u32 = 0;
static mut IO_HEAD: u32 = 0;
static mut IO_PHASE: u8 = 1;
static mut CID: u16 = 1;
static mut SECTORS: u64 = 0;
static mut MODEL: [u8; 40] = [0; 40];

fn log(m: &str) {
    crate::console::puts("[nvme] ");
    crate::console::puts(m);
    crate::console::puts("\n");
}
fn loghex(m: &str, v: u64) {
    crate::console::puts("[nvme] ");
    crate::console::puts(m);
    crate::console::puts("=0x");
    unsafe { crate::put_hex(v) };
    crate::console::puts("\n");
}

/// 向指定队列提交一条 64 字节命令并轮询完成；返回 NVMe 状态码（0 为成功，0xFFFF_FFFF 为超时）。
unsafe fn ring(admin: bool, e: &mut [u32; 16]) -> u32 {
    let base = BASE;
    let qsize = QSIZE;
    let stride = 4u32 << (DSTRD & 0xF);
    let tail_p: *mut u32 = if admin { &raw mut ADM_TAIL } else { &raw mut IO_TAIL };
    let head_p: *mut u32 = if admin { &raw mut ADM_HEAD } else { &raw mut IO_HEAD };
    let phase_p: *mut u8 = if admin { &raw mut ADM_PHASE } else { &raw mut IO_PHASE };
    let sq_base: *mut u32 = if admin {
        addr_of_mut!(ASQ) as *mut u32
    } else {
        addr_of_mut!(IOSQ) as *mut u32
    };
    let cq_base: *const u32 = if admin {
        addr_of!(ACQ) as *const u32
    } else {
        addr_of!(IOCQ) as *const u32
    };
    let cid = CID;
    CID = CID.wrapping_add(1);
    if CID == 0 {
        CID = 1;
    }
    e[0] = (e[0] & 0xFF) | ((cid as u32) << 16);
    let tail = *tail_p;
    let sq = sq_base.add((tail as usize) * 16);
    let mut i = 0usize;
    while i < 16 {
        write_volatile(sq.add(i), e[i]);
        i += 1;
    }
    fence(Ordering::SeqCst);
    *tail_p = (tail + 1) % qsize;
    let qid: u32 = if admin { 0 } else { 1 };
    mmio_w32(base + 0x1000 + (2 * qid) * stride, *tail_p);
    let mut spins: u64 = 0;
    loop {
        let head = *head_p;
        let cq = cq_base.add((head as usize) * 4);
        let dw3 = read_volatile(cq.add(3));
        let st = dw3 >> 16;
        if (st & 1) as u8 == *phase_p {
            let status = (st >> 1) & 0x7FFF;
            let mut nh = head + 1;
            if nh >= qsize {
                nh = 0;
                *phase_p ^= 1;
            }
            *head_p = nh;
            mmio_w32(base + 0x1000 + (2 * qid + 1) * stride, nh);
            fence(Ordering::SeqCst);
            return status;
        }
        spins += 1;
        if spins > 60_000_000 {
            return 0xFFFF_FFFF;
        }
    }
}

fn find_ctrl() -> Option<(u32, u32, u32)> {
    let mut bus = 0u32;
    while bus < 16 {
        let mut dev = 0u32;
        while dev < 32 {
            let id = pr(bus, dev, 0, 0);
            if id & 0xFFFF != 0xFFFF {
                let cls = pr(bus, dev, 0, 0x08);
                let class = (cls >> 24) & 0xFF;
                let sub = (cls >> 16) & 0xFF;
                let pi = (cls >> 8) & 0xFF;
                if class == 0x01 && sub == 0x08 && pi == 0x02 {
                    let bar0 = pr(bus, dev, 0, 0x10);
                    let bar1 = pr(bus, dev, 0, 0x14);
                    if bar0 & 1 == 0 {
                        if bar1 == 0 {
                            let base = bar0 & !0xF;
                            if base != 0 {
                                return Some((base, bus, dev));
                            }
                        } else {
                            crate::console::puts("[nvme] BAR above 4GiB, skipped\n");
                        }
                    }
                }
            }
            dev += 1;
        }
        bus += 1;
    }
    None
}

unsafe fn wait_rdy(want: bool, spin: u32) -> bool {
    let mut i = 0u32;
    while i < spin {
        let csts = mmio_r32(BASE + 0x1C);
        if (csts & 1 != 0) == want {
            return true;
        }
        i += 1;
    }
    false
}

fn admin_cmd(op: u8, nsid: u32, prp1: u64, cdw10: u32, cdw11: u32) -> u32 {
    let mut e = [0u32; 16];
    e[0] = op as u32;
    e[1] = nsid;
    e[6] = prp1 as u32;
    e[7] = (prp1 >> 32) as u32;
    e[10] = cdw10;
    e[11] = cdw11;
    unsafe { ring(true, &mut e) }
}

pub fn probe() -> Option<Disk> {
    unsafe {
        if INITED {
            return Some(Disk {
                sectors: SECTORS,
                lba48: true,
                model: MODEL,
                kind: Kind::Nvme,
                abar: BASE,
                port: 0,
            });
        }
    }
    let (base, bus, dev) = match find_ctrl() {
        Some(x) => x,
        None => return None,
    };
    unsafe {
        BASE = base;
        let cmd = pr(bus, dev, 0, 0x04);
        pw(bus, dev, 0, 0x04, cmd | 0x6);
        // 关中断
        mmio_w32(base + 0x0C, 0xFFFF_FFFF);
        mmio_w32(base + 0x10, 0xFFFF_FFFF);
        let cap = mmio_r64(base);
        let mqes = (cap & 0xFFFF) as u32;
        let dstrd = ((cap >> 32) & 0xF) as u32;
        DSTRD = dstrd;
        let qsize = if mqes + 1 < 64 { mqes + 1 } else { 64 };
        if qsize < 2 {
            log("too small queue");
            return None;
        }
        QSIZE = qsize;
        let ver = mmio_r32(base + 0x08);
        loghex("ver", ver as u64);

        // 复位控制器
        let cc = mmio_r32(base + 0x14);
        mmio_w32(base + 0x14, cc & !1);
        if !wait_rdy(false, 20_000_000) {
            log("reset timeout");
            return None;
        }

        // Admin 队列
        ADM_TAIL = 0;
        ADM_HEAD = 0;
        ADM_PHASE = 1;
        let asq = addr_of!(ASQ) as u64;
        let acq = addr_of!(ACQ) as u64;
        mmio_w32(base + 0x24, (qsize - 1) | ((qsize - 1) << 16));
        mmio_w32(base + 0x28, asq as u32);
        mmio_w32(base + 0x2C, (asq >> 32) as u32);
        mmio_w32(base + 0x30, acq as u32);
        mmio_w32(base + 0x34, (acq >> 32) as u32);
        // EN=1, CSS=0(NVM), MPS=0(4K), AMS=0, SHN=0, IOSQES=6(64B), IOCQES=4(16B)
        mmio_w32(base + 0x14, 1 | (6 << 16) | (4 << 20));
        if !wait_rdy(true, 40_000_000) {
            log("enable timeout");
            return None;
        }
        log("controller ready");

        // Identify Controller（型号）
        let ident = addr_of!(IDENT) as u64;
        let st = admin_cmd(0x06, 0, ident, 1, 0);
        if st != 0 {
            loghex("identify ctrl status", st as u64);
            return None;
        }
        let ip = addr_of!(IDENT) as *const u8;
        let mut midx = 0usize;
        while midx < 40 {
            MODEL[midx] = read_volatile(ip.add(24 + midx));
            midx += 1;
        }

        // Identify Namespace 1
        let st = admin_cmd(0x06, 1, ident, 0, 0);
        if st != 0 {
            loghex("identify ns status", st as u64);
            return None;
        }
        let mut nsze = [0u8; 8];
        let mut i = 0;
        while i < 8 {
            nsze[i] = read_volatile(ip.add(i));
            i += 1;
        }
        let sectors = u64::from_le_bytes(nsze);
        let flbas = read_volatile(ip.add(26)) & 0xF;
        let lbaf = 128 + (flbas as usize) * 4;
        let lbads = read_volatile(ip.add(lbaf + 2));
        loghex("sectors", sectors);
        loghex("lbads", lbads as u64);
        if lbads != 9 {
            log("only 512-byte LBA supported");
            return None;
        }
        if sectors == 0 {
            log("zero namespace");
            return None;
        }
        SECTORS = sectors;

        // I/O 完成队列（qid=1）
        let iocq = addr_of!(IOCQ) as u64;
        let iosq = addr_of!(IOSQ) as u64;
        let st = admin_cmd(0x05, 0, iocq, 1 | ((qsize - 1) << 16), 1);
        if st != 0 {
            loghex("create cq status", st as u64);
            return None;
        }
        // I/O 提交队列（qid=1，绑定 CQID=1）
        let st = admin_cmd(0x01, 0, iosq, 1 | ((qsize - 1) << 16), 1 | (1 << 16));
        if st != 0 {
            loghex("create sq status", st as u64);
            return None;
        }
        log("io queues ready");
        INITED = true;
        crate::pci::mark_bound(bus as u8, dev as u8, 0, crate::pci::DRV_NVME);
        Some(Disk {
            sectors: SECTORS,
            lba48: true,
            model: MODEL,
            kind: Kind::Nvme,
            abar: BASE,
            port: 0,
        })
    }
}

fn io_cmd(op: u8, lba: u64) -> u32 {
    let buf = unsafe { addr_of!(BUF) as u64 };
    let mut e = [0u32; 16];
    e[0] = op as u32;
    e[1] = 1;
    e[6] = buf as u32;
    e[7] = (buf >> 32) as u32;
    e[10] = lba as u32;
    e[11] = (lba >> 32) as u32;
    e[12] = 0; // NLB=1（0 基），单扇区
    unsafe { ring(false, &mut e) }
}

pub fn read(_d: &Disk, lba: u64, buf: &mut [u8; 512]) -> bool {
    unsafe {
        if !INITED {
            return false;
        }
        let st = io_cmd(0x02, lba);
        if st != 0 {
            loghex("read status", st as u64);
            return false;
        }
        let p = addr_of!(BUF) as *const u8;
        let mut i = 0;
        while i < 512 {
            buf[i] = read_volatile(p.add(i));
            i += 1;
        }
        true
    }
}

pub fn write(_d: &Disk, lba: u64, buf: &[u8; 512]) -> bool {
    unsafe {
        if !INITED {
            return false;
        }
        let p = addr_of_mut!(BUF) as *mut u8;
        let mut i = 0;
        while i < 512 {
            write_volatile(p.add(i), buf[i]);
            i += 1;
        }
        fence(Ordering::SeqCst);
        let st = io_cmd(0x01, lba);
        if st != 0 {
            loghex("write status", st as u64);
            return false;
        }
        true
    }
}
