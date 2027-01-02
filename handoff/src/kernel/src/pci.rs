// wfOS x64 · PCI 设备枚举、资源发现与驱动绑定（驱动框架 v0）
// 读取配置空间：vendor/device、class、BAR0–BAR5、IRQ line、command/status；
// 记录哪些设备已被内核里真实初始化成功的驱动绑定（网卡 / AHCI / IDE）。
// 不含 ACPI 命名空间、IRP 式异步 I/O、PnP/电源、IOMMU 或用户态驱动宿主。
#[derive(Clone, Copy)]
pub struct PciDev {
    pub bus: u8,
    pub dev: u8,
    pub func: u8,
    pub vendor: u16,
    pub device: u16,
    pub class: u8,
    pub subclass: u8,
    pub progif: u8,
    pub bars: [u32; 6],
    pub irq: u8,
    pub cmd: u16,
    pub status: u16,
}

const ZERO: PciDev = PciDev {
    bus: 0,
    dev: 0,
    func: 0,
    vendor: 0,
    device: 0,
    class: 0,
    subclass: 0,
    progif: 0,
    bars: [0; 6],
    irq: 0,
    cmd: 0,
    status: 0,
};
static mut DEVS: [PciDev; 32] = [ZERO; 32];
static mut N: usize = 0;
static mut DONE: bool = false;

pub const DRV_NONE: u8 = 0;
pub const DRV_NET: u8 = 1;
pub const DRV_AHCI: u8 = 2;
pub const DRV_IDE: u8 = 3;
pub const DRV_NVME: u8 = 4;
pub const DRV_UHCI: u8 = 5;
pub const DRV_HDA: u8 = 6;
static mut BOUND: [u8; 32] = [0; 32];
static mut BN: usize = 0;

unsafe fn outl(port: u16, v: u32) {
    core::arch::asm!("out dx, eax", in("dx") port, in("eax") v, options(nostack, preserves_flags));
}
unsafe fn inl(port: u16) -> u32 {
    let v: u32;
    core::arch::asm!("in eax, dx", in("dx") port, out("eax") v, options(nostack, preserves_flags));
    v
}
fn rd32(bus: u8, dev: u8, func: u8, off: u8) -> u32 {
    let addr = 0x8000_0000u32
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | ((off as u32) & 0xFC);
    unsafe {
        outl(0xCF8, addr);
        inl(0xCFC)
    }
}

pub fn scan() -> usize {
    unsafe {
        if DONE {
            return N;
        }
        DONE = true;
        let mut bus = 0u8;
        while bus < 16 && N < DEVS.len() {
            let mut dev = 0u8;
            while dev < 32 && N < DEVS.len() {
                let id0 = rd32(bus, dev, 0, 0);
                if id0 != 0xFFFF_FFFF {
                    let htype = (rd32(bus, dev, 0, 0x0C) >> 16) & 0x80;
                    let maxfn = if htype != 0 { 8u8 } else { 1u8 };
                    let mut func = 0u8;
                    while func < maxfn && N < DEVS.len() {
                        let id = rd32(bus, dev, func, 0);
                        let vendor = (id & 0xFFFF) as u16;
                        if vendor != 0xFFFF {
                            let cls = rd32(bus, dev, func, 0x08);
                            let cmdst = rd32(bus, dev, func, 0x04);
                            let mut bars = [0u32; 6];
                            let mut k = 0usize;
                            while k < 6 {
                                bars[k] = rd32(bus, dev, func, (0x10 + k as u8 * 4) as u8);
                                k += 1;
                            }
                            let d = PciDev {
                                bus,
                                dev,
                                func,
                                vendor,
                                device: (id >> 16) as u16,
                                class: (cls >> 24) as u8,
                                subclass: ((cls >> 16) & 0xFF) as u8,
                                progif: ((cls >> 8) & 0xFF) as u8,
                                bars,
                                irq: (rd32(bus, dev, func, 0x3C) & 0xFF) as u8,
                                cmd: (cmdst & 0xFFFF) as u16,
                                status: (cmdst >> 16) as u16,
                            };
                            DEVS[N] = d;
                            N += 1;
                        }
                        func += 1;
                    }
                }
                dev += 1;
            }
            bus += 1;
        }
        N
    }
}

pub fn count() -> usize {
    scan()
}

pub fn get(i: usize) -> PciDev {
    scan();
    unsafe {
        if i < N {
            DEVS[i]
        } else {
            ZERO
        }
    }
}

/// 返回第一个有效 BAR：(BAR 编号 0–5, 地址, 是否为 I/O 端口)。64 位 MMIO BAR 会合并高 32 位。
pub fn first_bar(d: &PciDev) -> (usize, u64, bool) {
    let mut k = 0usize;
    while k < 6 {
        let raw = d.bars[k];
        if raw != 0 && raw != 0xFFFF_FFFF {
            if raw & 1 != 0 {
                return (k, (raw & !3) as u64, true);
            }
            let mut addr = (raw & !0xF) as u64;
            if raw & 0x6 == 0x4 && k + 1 < 6 {
                addr |= (d.bars[k + 1] as u64) << 32;
            }
            return (k, addr, false);
        }
        k += 1;
    }
    (0, 0, false)
}

/// 把 PCI 设备匹配到当前随镜像内置的驱动/固件路径；未覆盖的诚实返回“无匹配”。
pub fn driver_name(d: PciDev) -> &'static str {
    if d.vendor == 0x8086
        && (d.device == 0x100E || d.device == 0x100F || d.device == 0x10D3 || d.device == 0x15B8 || d.device == 0x15B7 || d.device == 0x15B9)
    {
        return "e1000 网卡";
    }
    if d.vendor == 0x10EC && matches!(d.device, 0x8139 | 0x8136 | 0x8167 | 0x8168 | 0x8169 | 0x8111 | 0x8100 | 0x8101) {
        return "RTL8139 网卡";
    }
    if d.class == 0x01 && d.subclass == 0x06 {
        return "AHCI 存储";
    }
    if d.class == 0x01 && d.subclass == 0x08 {
        return "NVMe 存储";
    }
    if d.class == 0x01 && d.subclass == 0x01 {
        return "IDE 存储";
    }
    if d.class == 0x03 {
        return "帧缓冲显示";
    }
    if d.class == 0x0C && d.subclass == 0x03 && d.progif == 0x00 {
        return "USB UHCI";
    }
    if d.class == 0x04 && d.subclass == 0x03 {
        return "Intel HDA 音频";
    }
    if d.class == 0x06 {
        return "PCI 总线";
    }
    "无匹配"
}

fn find_idx(bus: u8, dev: u8, func: u8) -> Option<usize> {
    scan();
    unsafe {
        let mut i = 0usize;
        while i < N {
            if DEVS[i].bus == bus && DEVS[i].dev == dev && DEVS[i].func == func {
                return Some(i);
            }
            i += 1;
        }
    }
    None
}

/// 由真实初始化成功的驱动调用，把设备标记为已绑定。
pub fn mark_bound(bus: u8, dev: u8, func: u8, kind: u8) {
    if let Some(i) = find_idx(bus, dev, func) {
        unsafe {
            if BOUND[i] == DRV_NONE {
                BOUND[i] = kind;
                BN += 1;
            }
        }
    }
}

/// 按 class/subclass 绑定（例如 legacy IDE 驱动绑定到 PIIX IDE 功能），只取第一个未绑定匹配项。
pub fn mark_class_bound(class: u8, subclass: u8, kind: u8) {
    scan();
    unsafe {
        let mut i = 0usize;
        while i < N {
            if BOUND[i] == DRV_NONE && DEVS[i].class == class && DEVS[i].subclass == subclass {
                BOUND[i] = kind;
                BN += 1;
                return;
            }
            i += 1;
        }
    }
}

pub fn bound(i: usize) -> u8 {
    scan();
    unsafe {
        if i < N {
            BOUND[i]
        } else {
            DRV_NONE
        }
    }
}

pub fn bound_count() -> usize {
    scan();
    unsafe { BN }
}

pub fn drv_label(k: u8) -> &'static str {
    match k {
        DRV_NET => "网卡",
        DRV_AHCI => "AHCI",
        DRV_IDE => "IDE",
        DRV_NVME => "NVMe",
        DRV_UHCI => "UHCI",
        DRV_HDA => "HDA",
        _ => "",
    }
}
