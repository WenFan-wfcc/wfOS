// wfOS x64 · PCI 设备枚举与内置驱动匹配（驱动框架 v0 的设备树起点）
// 仅做配置空间枚举与静态匹配，不替代 ACPI/IRP/PnP/IOMMU。
#[derive(Clone, Copy)]
pub struct PciDev {
    pub bus: u8,
    pub dev: u8,
    pub func: u8,
    pub vendor: u16,
    pub device: u16,
    pub class: u8,
    pub subclass: u8,
}

const ZERO: PciDev = PciDev { bus: 0, dev: 0, func: 0, vendor: 0, device: 0, class: 0, subclass: 0 };
static mut DEVS: [PciDev; 32] = [ZERO; 32];
static mut N: usize = 0;
static mut DONE: bool = false;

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
                            let d = PciDev {
                                bus,
                                dev,
                                func,
                                vendor,
                                device: (id >> 16) as u16,
                                class: (cls >> 24) as u8,
                                subclass: ((cls >> 16) & 0xFF) as u8,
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

/// 把 PCI 设备匹配到当前随镜像内置的驱动/固件路径；未覆盖的诚实返回“无匹配”。
pub fn driver_name(d: PciDev) -> &'static str {
    if d.vendor == 0x8086
        && (d.device == 0x100E || d.device == 0x100F || d.device == 0x10D3 || d.device == 0x15B8 || d.device == 0x15B7 || d.device == 0x15B9)
    {
        return "e1000 网卡";
    }
    if d.vendor == 0x10EC && d.device == 0x8139 {
        return "RTL8139 网卡";
    }
    if d.class == 0x01 && (d.subclass == 0x01 || d.subclass == 0x06) {
        return "ATA/AHCI 存储";
    }
    if d.class == 0x03 {
        return "帧缓冲显示";
    }
    if d.class == 0x06 {
        return "PCI 总线";
    }
    "无匹配"
}
