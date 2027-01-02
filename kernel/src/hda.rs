// wfOS x64 · Intel HDA 音频（控制器 + CORB/RIRB + 输出流 DMA）
// 仅验证 QEMU intel-hda + hda-output codec（NID2 DAC -> NID3 line-out）；
// 固定 48kHz/16-bit/立体声，启动时播放一段 0.6s 三音提示音；无中断、无录音、无通用 codec 拓扑遍历。
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{fence, Ordering};

const GCAP: u32 = 0x00;
const GCTL: u32 = 0x08;
const STATESTS: u32 = 0x0E;
const INTCTL: u32 = 0x20;
const INTSTS: u32 = 0x24;
const CORBLBASE: u32 = 0x40;
const CORBUBASE: u32 = 0x44;
const CORBWP: u32 = 0x48;
const CORBRP: u32 = 0x4A;
const CORBCTL: u32 = 0x4C;
const RIRBLBASE: u32 = 0x50;
const RIRBUBASE: u32 = 0x54;
const RIRBWP: u32 = 0x58;
const RINTCNT: u32 = 0x5A;
const RIRBCTL: u32 = 0x5C;
const SD_CTL: u32 = 0x00;
const SD_STS: u32 = 0x03;
const SD_LPIB: u32 = 0x04;
const SD_CBL: u32 = 0x08;
const SD_LVI: u32 = 0x0C;
const SD_FORMAT: u32 = 0x12;
const SD_BDLPL: u32 = 0x18;
const SD_BDLPU: u32 = 0x1C;

const CHIME_LEN: usize = 115_200; // 0.6s, 48kHz, 16-bit, stereo
const CHUNK: usize = 4096;
const BDL_N: usize = (CHIME_LEN + CHUNK - 1) / CHUNK; // 29

#[repr(align(128))]
struct A128([u32; 256]);
#[repr(align(128))]
struct Rirb([u32; 512]);
#[repr(align(128))]
struct Bdl([u32; BDL_N * 4]);
#[repr(align(4096))]
struct Chime([u8; CHIME_LEN]);

static mut CORB: A128 = A128([0; 256]);
static mut RIRB: Rirb = Rirb([0; 512]);
static mut BDL: Bdl = Bdl([0; BDL_N * 4]);
static mut CHIME: Chime = Chime([0; CHIME_LEN]);
#[repr(align(128))]
struct RecBdl([u32; 4]);
#[repr(align(4096))]
struct RecBuf([u8; 131072]);
static mut REC_BDL: RecBdl = RecBdl([0; 4]);
static mut REC_BUF: RecBuf = RecBuf([0; 131072]);
static mut ADC_NID: u32 = 0;
static mut PIN_IN_NID: u32 = 0;
static mut BASE: u32 = 0;
static mut CORB_WP: u32 = 0;
static mut RIRB_RP: u32 = 0;
static mut SD_BASE: u32 = 0;
static mut READY: bool = false;
static mut VOLUME: u8 = 4;
static mut MUTE: bool = false;
static mut IRQ_OK: bool = false;
static mut IRQ_SEEN: bool = false;
static mut IRQ_N: u32 = 0;
static mut IRQ_LINE: u8 = 0;

fn outl(p: u16, v: u32) {
    unsafe { core::arch::asm!("out dx, eax", in("dx") p, in("eax") v, options(nostack, preserves_flags)) }
}
fn inl(p: u16) -> u32 {
    let v: u32;
    unsafe { core::arch::asm!("in eax, dx", in("dx") p, out("eax") v, options(nostack, preserves_flags)) }
    v
}
fn pr(bus: u32, dev: u32, off: u32) -> u32 {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (off & 0xFC);
    unsafe { outl(0xCF8, a); inl(0xCFC) }
}
fn pw(bus: u32, dev: u32, off: u32, v: u32) {
    let a = 0x8000_0000 | (bus << 16) | (dev << 11) | (off & 0xFC);
    unsafe { outl(0xCF8, a); outl(0xCFC, v); }
}
fn r32(a: u32) -> u32 {
    unsafe { read_volatile(a as *const u32) }
}
fn w32(a: u32, v: u32) {
    unsafe { write_volatile(a as *mut u32, v) }
}
fn r16(a: u32) -> u16 {
    unsafe { read_volatile(a as *const u16) }
}
fn w16(a: u32, v: u16) {
    unsafe { write_volatile(a as *mut u16, v) }
}
fn w8(a: u32, v: u8) {
    unsafe { write_volatile(a as *mut u8, v) }
}
fn delay_ms(ms: u64) {
    crate::arch::wait_ticks((ms + 9) / 10);
}
fn log(s: &str) {
    crate::console::puts("[hda] ");
    crate::console::puts(s);
    crate::console::puts("\n");
}
fn loghex(m: &str, v: u32) {
    crate::console::puts("[hda] ");
    crate::console::puts(m);
    crate::console::puts("=0x");
    unsafe { crate::put_hex(v as u64) };
    crate::console::puts("\n");
}

fn find() -> Option<(u32, u32, u32)> {
    let mut bus = 0u32;
    while bus < 16 {
        let mut dev = 0u32;
        while dev < 32 {
            let id = pr(bus, dev, 0);
            if id & 0xFFFF != 0xFFFF {
                let cls = pr(bus, dev, 0x08);
                if (cls >> 24) & 0xFF == 0x04 && (cls >> 16) & 0xFF == 0x03 {
                    let bar0 = pr(bus, dev, 0x10);
                    let bar1 = pr(bus, dev, 0x14);
                    if bar0 & 1 == 0 && bar0 != 0 {
                        if bar1 == 0 {
                            return Some((bar0 & !0xF, bus, dev));
                        } else {
                            log("BAR above 4GiB, skipped");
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

/// 发送一条 codec verb 并等待 RIRB 响应；返回 0 表示超时/失败。
unsafe fn verb(cmd: u32) -> u32 {
    let wp = (CORB_WP + 1) & 0xFF;
    let corb = addr_of_mut!(CORB) as *mut u32;
    write_volatile(corb.add(wp as usize), cmd);
    fence(Ordering::SeqCst);
    CORB_WP = wp;
    w16(BASE + CORBWP, wp as u16);
    let mut i = 0u32;
    while i < 80_000_000 {
        let rwp = (r16(BASE + RIRBWP) & 0xFF) as u32;
        if rwp != RIRB_RP {
            RIRB_RP = rwp;
            let rirb = addr_of_mut!(RIRB) as *const u32;
            let resp = read_volatile(rirb.add((rwp * 2) as usize));
            fence(Ordering::SeqCst);
            return resp;
        }
        i += 1;
    }
    loghex("verb timeout cmd", cmd);
    0
}

fn set_codec_power(nid: u32) {
    unsafe {
        let _ = verb((nid << 20) | (0x705 << 8));
    }
}

/// 生成 0.6s 三音提示音（660/880/1320 Hz，各 0.2s，带包络）到 CHIME。
fn build_chime() {
    unsafe {
        let p = addr_of_mut!(CHIME) as *mut u8;
        let notes = [660u32, 880u32, 1320u32];
        let per = 9600usize; // 0.2s @48k
        let mut i = 0usize;
        while i < per * 3 {
            let ni = i / per;
            let k = i % per;
            let freq = notes[ni] as u64;
            // 相位累加（用整数近似，避免浮点）：phase = (k * freq * 2^32 / 48000) mod 2^32
            let phase = ((k as u64 * freq) << 32) / 48000u64;
            let ph = (phase & 0xFFFF_FFFF) as u64;
            let idx = (ph >> 24) & 0xFF; // 相位高 8 位作为查表索引
            let s = sine8(idx as usize);
            // 包络：10ms 起音、40ms 收尾，中段 0.75
            let attack = if k < 480 { k as i32 } else { 480 };
            let rel = per - k;
            let release = if rel < 1920 { rel as i32 } else { 1920 };
            let env = ((attack as i64 * 1000 / 480).min(release as i64 * 1000 / 1920)).min(1000);
            let amp = (s as i64 * 12000 * env) / (127 * 1000);
            let v = amp.clamp(-32767, 32767) as i16;
            let b = v.to_le_bytes();
            write_volatile(p.add(i * 4), b[0]);
            write_volatile(p.add(i * 4 + 1), b[1]);
            write_volatile(p.add(i * 4 + 2), b[0]);
            write_volatile(p.add(i * 4 + 3), b[1]);
            i += 1;
        }
    }
}

/// 8-bit 正弦查表（0..255 → -127..127）。
fn sine8(i: usize) -> i32 {
    // 近似：用 16 段折线生成，足够产生可辨音调；避免引入浮点。
    let x = (i & 0xFF) as i32;
    let (neg, y) = if x >= 128 { (true, x - 128) } else { (false, x) };
    let tri = if y < 64 { y } else { 128 - y }; // 0..64
    let v = tri * 127 / 64;
    if neg { -v } else { v }
}

fn apply_amp() {
    unsafe {
        let lvl = VOLUME.min(4) as usize;
        let gains = [0x10u32, 0x20, 0x30, 0x3A, 0x4A];
        let g = gains[lvl];
        let payload = 0xB000u32 | (if MUTE { 0x80 } else { 0 }) | g;
        let _ = verb((2 << 20) | (0x3 << 16) | payload);
        loghex("amp payload", payload);
    }
}

pub fn set_volume(level: u8) {
    unsafe {
        VOLUME = level.min(4);
        apply_amp();
        crate::persist::audio_save();
    }
}

/// 从配置盘恢复音量/静音（hda::init 调用 apply_amp/提示音前调用；避免反向保存）
pub fn restore_settings(vol: u8, mute: bool) {
    unsafe {
        VOLUME = vol.min(4);
        MUTE = mute;
        if READY {
            apply_amp();
        }
    }
}

pub fn volume() -> u8 { unsafe { VOLUME } }
pub fn mute() -> bool { unsafe { MUTE } }

pub fn volume_up() -> bool {
    unsafe {
        if VOLUME < 4 {
            VOLUME += 1;
            apply_amp();
            crate::persist::audio_save();
            true
        } else {
            false
        }
    }
}
pub fn volume_down() -> bool {
    unsafe {
        if VOLUME > 0 {
            VOLUME -= 1;
            apply_amp();
            crate::persist::audio_save();
            true
        } else {
            false
        }
    }
}
pub fn toggle_mute() -> bool {
    unsafe {
        MUTE = !MUTE;
        apply_amp();
        crate::persist::audio_save();
        MUTE
    }
}

unsafe fn record_selftest(base: u32) {
    let adc = ADC_NID;
    let pin = PIN_IN_NID;
    if adc == 0 || pin == 0 {
        return;
    }
    let sd_in = base + 0x80; // 输入流 0（ISS=4 时位于 0x80）
    let rb = addr_of_mut!(REC_BUF) as u32;
    let bp = addr_of_mut!(REC_BDL) as *mut u32;
    write_volatile(bp.add(0), rb);
    write_volatile(bp.add(1), 0);
    write_volatile(bp.add(2), 131072);
    write_volatile(bp.add(3), 0);
    // ADC 与输入 pin 上电 + 输入引脚使能 + ADC 选择流标签 2/通道 0 + 48k/16bit/stereo
    let connlen = verb((adc << 20) | (0xF00 << 8) | 0x0E);
    let conn0 = verb((adc << 20) | (0xF02 << 8) | 0);
    let conn1 = verb((adc << 20) | (0xF02 << 8) | 1);
    let pincap = verb((pin << 20) | (0xF00 << 8) | 0x0C);
    let _ = verb((adc << 20) | (0x701 << 8) | 0);
    loghex("adc connlen", connlen);
    loghex("adc conn0", conn0);
    loghex("adc conn1", conn1);
    loghex("pin caps", pincap);
    set_codec_power(adc);
    set_codec_power(pin);
    let _ = verb((pin << 20) | (0x707 << 8) | 0x20);
    let _ = verb((adc << 20) | (0x706 << 8) | 0x20);
    let _ = verb((adc << 20) | (0x2 << 16) | 0x0011);
    w32(sd_in + SD_CTL, 1);
    delay_ms(2);
    w32(sd_in + SD_CTL, 0);
    delay_ms(2);
    w32(sd_in + SD_CBL, 131072);
    w16(sd_in + SD_LVI, 0);
    w16(sd_in + SD_FORMAT, 0x0011);
    w32(sd_in + SD_BDLPL, addr_of!(REC_BDL) as u32);
    w32(sd_in + SD_BDLPU, 0);
    fence(Ordering::SeqCst);
    w32(sd_in + SD_CTL, (2 << 20) | 0x2);
    // 先启动输入采集，再播放输出提示音：使用 ALSA Loopback 时可将提示音回环进 ADC 得到非静音采样
    start_chime();
    delay_ms(80);
    let lpib = r32(sd_in + SD_LPIB);
    let ctl_now = r32(sd_in + SD_CTL);
    w32(sd_in + SD_CTL, 0);
    let buf = &*(addr_of!(REC_BUF) as *const [u8; 131072]);
    let mut nz = 0usize;
    let mut peak = 0i32;
    let mut i = 0usize;
    while i + 1 < 131072 {
        let smp = i16::from_le_bytes([buf[i], buf[i + 1]]) as i32;
        if smp != 0 {
            nz += 2;
        }
        let a = smp.abs();
        if a > peak {
            peak = a;
        }
        i += 2;
    }
    crate::console::puts("[hda] rec adc=");
    crate::put_num(adc as u64);
    crate::console::puts(" pin=");
    crate::put_num(pin as u64);
    crate::console::puts(" lpib=");
    crate::put_num(lpib as u64);
    crate::console::puts(" ctl=0x");
    crate::put_hex(ctl_now as u64);
    crate::console::puts(" nonzero=");
    crate::put_num(nz as u64);
    crate::console::puts(" peak=");
    crate::put_num(peak as u64);
    crate::console::puts("\n");
}

#[no_mangle]
pub extern "C" fn hda_irq_handler() {
    unsafe {
        if BASE == 0 {
            return;
        }
        let sts = r32(BASE + INTSTS);
        let sd = SD_BASE;
        let lpib = if sd != 0 { r32(sd + SD_LPIB) } else { 0 };
        IRQ_N = IRQ_N.wrapping_add(1);
        if IRQ_N <= 4 {
            crate::console::puts("[hda] irq n=");
            crate::put_num(IRQ_N as u64);
            crate::console::puts(" intsts=0x");
            crate::put_hex(sts as u64);
            crate::console::puts(" lpib=0x");
            crate::put_hex(lpib as u64);
            crate::console::puts("\n");
        }
        if sd != 0 {
            w8(sd + SD_STS, 0xFF);
        }
        w32(BASE + INTSTS, sts);
        w32(BASE + INTCTL, 0);
        IRQ_SEEN = true;
    }
}

fn start_chime() {
    unsafe {
        let sd = SD_BASE;
        if sd == 0 {
            return;
        }
        w32(sd + SD_CTL, 0);
        delay_ms(2);
        w32(sd + SD_CBL, CHIME_LEN as u32);
        w16(sd + SD_LVI, (BDL_N - 1) as u16);
        w16(sd + SD_FORMAT, 0x0011);
        w32(sd + SD_BDLPL, addr_of_mut!(BDL) as u32);
        w32(sd + SD_BDLPU, 0);
        fence(Ordering::SeqCst);
        // 最后一条 BDL 置 IOC，流控制开 IOCE；允许 HDA 全局/流中断后等待真实 IRQ
        let bp = addr_of_mut!(BDL) as *mut u32;
        write_volatile(bp.add((BDL_N - 1) * 4 + 3), 1); // IOC
        IRQ_SEEN = false;
        IRQ_N = 0;
        if IRQ_OK {
            w32(BASE + INTCTL, 0xFFFF_FFFF);
        }
        fence(Ordering::SeqCst);
        w32(sd + SD_CTL, (1 << 20) | 0x6);
        let t0 = crate::arch::TICKS;
        while !IRQ_SEEN && crate::arch::TICKS.wrapping_sub(t0) < 90 {
            core::hint::spin_loop();
        }
        let waited = crate::arch::TICKS.wrapping_sub(t0);
        let lpib = r32(sd + SD_LPIB);
        w32(sd + SD_CTL, 0);
        if IRQ_OK {
            w32(BASE + INTCTL, 0);
        }
        crate::console::puts("[hda] chime irq_seen=");
        crate::put_num(IRQ_SEEN as u64);
        crate::console::puts(" waited=");
        crate::put_num(waited);
        crate::console::puts(" ok=");
        crate::put_num(IRQ_OK as u64);
        crate::console::puts("\n");
        loghex("chime done lpib", lpib);
    }
}

pub fn play_chime() -> bool {
    unsafe {
        if !READY || SD_BASE == 0 {
            return false;
        }
        log("chime replay");
        start_chime();
        true
    }
}

pub fn init() {
    unsafe {
        if READY {
            return;
        }
        let (base, bus, dev) = match find() {
            Some(x) => x,
            None => return,
        };
        BASE = base;
        let cmd = pr(bus, dev, 0x04);
        pw(bus, dev, 0x04, cmd | 0x6);
        let gcap = r16(base + GCAP);
        loghex("gcap", gcap as u32);
        // 复位：GCTL reset=1 再清 0（QEMU 在清除时执行冷复位）
        w32(base + GCTL, 1);
        delay_ms(3);
        w32(base + GCTL, 0);
        delay_ms(3);
        w32(base + INTCTL, 0);

        // 等待 codec 出现
        let mut st = 0u16;
        let mut t = 0u32;
        while t < 200 {
            st = r16(base + STATESTS);
            if st & 0xF != 0 {
                break;
            }
            delay_ms(2);
            t += 1;
        }
        loghex("statests", st as u32);
        if st & 0xF == 0 {
            log("no codec found");
            return;
        }
        w16(base + STATESTS, 0xFFFF);

        // CORB
        let corb = addr_of_mut!(CORB) as u32;
        let rirb = addr_of_mut!(RIRB) as u32;
        CORB_WP = 0;
        RIRB_RP = 0;
        w32(base + CORBLBASE, corb);
        w32(base + CORBUBASE, 0);
        w16(base + CORBWP, 0);
        w16(base + CORBRP, 0x8000);
        w16(base + CORBRP, 0);
        w32(base + RIRBLBASE, rirb);
        w32(base + RIRBUBASE, 0);
        w16(base + RIRBWP, 0);
        w16(base + RIRBWP, 0x8000); // 复位 RIRB 写指针
        w16(base + RINTCNT, 0xFF);
        w8(base + RIRBCTL, 0x2); // DMA_EN
        w8(base + CORBCTL, 0x2); // RUN
        fence(Ordering::SeqCst);

        // codec 0 根节点：vendor/device id
        let vid = verb(0x000F_0000);
        loghex("codec vid/device", vid);
        if (vid >> 16) != 0x1AF4 {
            log("not QEMU HDA codec topology, skipped");
            return;
        }
        // 确认 NID2=DAC(type 0)、NID3=pin(type 4)
        let c2 = verb(0x002F_0009);
        let c3 = verb(0x003F_0009);
        let t2 = (c2 >> 20) & 0xF;
        let t3 = (c3 >> 20) & 0xF;
        loghex("nid2 type", t2);
        loghex("nid3 type", t3);
        if t2 != 0 || t3 != 4 {
            log("unexpected widget topology, skipped");
            return;
        }
        // 扫描 codec widget：寻找 ADC(type=1) 与输入 pin(type=4 且非 NID3 输出 pin)
        let nc = verb(0x000F_0004);
        let mut start = (nc & 0xFF) as u32;
        let mut count = ((nc >> 8) & 0xFF) as u32;
        if start == 0 || count == 0 || count > 16 {
            start = 1;
            count = 12;
        }
        let mut nid = start;
        let last = start.saturating_add(count.min(24));
        while nid < last {
            let cap = verb((nid << 20) | 0xF_0009);
            let ty = (cap >> 20) & 0xF;
            if ty == 1 && ADC_NID == 0 {
                ADC_NID = nid;
            } else if ty == 4 && nid != 3 && PIN_IN_NID == 0 {
                PIN_IN_NID = nid;
            }
            nid += 1;
        }
        loghex("codec nodecount", nc);
        loghex("adc nid", ADC_NID);
        loghex("input pin", PIN_IN_NID);
        set_codec_power(1);
        set_codec_power(2);
        set_codec_power(3);
        // 安装 HDA PCI INTx 中断（QEMU PIIX IRQ 通常为 11）
        let irq = (pr(bus, dev, 0x3C) & 0xFF) as u8;
        IRQ_LINE = irq;
        if irq < 16 {
            crate::arch::enable_irq_line(irq);
            IRQ_OK = true;
            loghex("irq line", irq as u32);
        } else {
            loghex("irq invalid line", irq as u32);
        }
        // 先恢复配置盘中的音量/静音（若存在），再应用到 DAC；首次启动保持默认 5/5 未静音
        let _ = crate::persist::audio_load();
        // DAC 输出音量/静音应用
        apply_amp();
        // 引脚输出使能
        let _ = verb((3 << 20) | (0x707 << 8) | 0x40);
        // 48kHz / 16-bit / 立体声
        let _ = verb((2 << 20) | (0x2 << 16) | 0x0011);
        let _ = verb((2 << 20) | (0x706 << 8) | 0x10); // stream tag 1, channel 0

        build_chime();
        let chime = addr_of_mut!(CHIME) as u32;
        let bdl = addr_of_mut!(BDL) as u32;
        let bp = addr_of_mut!(BDL) as *mut u32;
        let mut i = 0usize;
        while i < BDL_N {
            let off = i * CHUNK;
            let len = (CHIME_LEN - off).min(CHUNK);
            write_volatile(bp.add(i * 4), chime + off as u32);
            write_volatile(bp.add(i * 4 + 1), 0);
            write_volatile(bp.add(i * 4 + 2), len as u32);
            write_volatile(bp.add(i * 4 + 3), 0);
            i += 1;
        }
        fence(Ordering::SeqCst);

        // 输出流基址：0x80 + 0x20*(ISS + out_index)；QEMU ISS=4，out0→0x100
        let iss = ((gcap >> 8) & 0xF) as u32;
        let oss = ((gcap >> 12) & 0xF) as u32;
        if oss == 0 {
            log("no output stream");
            return;
        }
        let sd = base + 0x80 + (iss + 0) * 0x20;
        SD_BASE = sd;
        // 流复位
        w32(sd + SD_CTL, 0x1);
        delay_ms(2);
        w32(sd + SD_CTL, 0x0);
        delay_ms(2);
        w32(sd + SD_CBL, CHIME_LEN as u32);
        w16(sd + SD_LVI, (BDL_N - 1) as u16);
        w16(sd + SD_FORMAT, 0x0011);
        w32(sd + SD_BDLPL, bdl);
        w32(sd + SD_BDLPU, 0);
        fence(Ordering::SeqCst);
        READY = true;
        crate::pci::mark_bound(bus as u8, dev as u8, 0, crate::pci::DRV_HDA);
        log("chime started (48k/16/s2, tag=1)");
        if ADC_NID != 0 && PIN_IN_NID != 0 {
            record_selftest(base);
        } else {
            log("record skipped: no ADC/input pin in topology");
            start_chime();
        }
    }
}

pub fn ready() -> bool {
    unsafe { READY }
}
