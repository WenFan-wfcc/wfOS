// wfOS x64 · 鼠标指针加速与滚轮设置
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
//
// 指针加速曲线移植自 Apple 开源 IOHIDFamily 的默认加速度表：
//   IOHIDEventSystemPlugIns/IOHIDPointerScrollFilter.cpp（defaultAccelTable）
//   IOHIDEventSystemPlugIns/IOHIDAcceleration.cpp（IOHIDPointerAccelerator）
//   IOHIDEventSystemPlugIns/IOHIDAccelerationAlgorithm.cpp（IOHIDTableAcceleration）
// 表项原始值 16.16 定点；x 按 400dpi/67Hz 归一化，y 按 96/67 光标缩放。
// 这里保存归一化后的 Q16.16 点，并在每次 PS/2 事件上按速度查表插值；
// 低速段斜率约 0.20，高速段加速后封顶约 215 逻辑像素/事件（速度 1.0×）。
// 绝对坐标邮箱（调试注入）不经过本曲线，见 desktop::mouse_poll。

pub const SPEED_LABELS: [&str; 7] = ["0.5×", "0.75×", "1.0×", "1.25×", "1.5×", "1.75×", "2.0×"];
pub const LINE_LABELS: [&str; 10] = ["1 行", "2 行", "3 行", "4 行", "5 行", "6 行", "7 行", "8 行", "9 行", "10 行"];

const SPEED_Q16: [i64; 7] = [32768, 49152, 65536, 81920, 98304, 114688, 131072];

// (速度 v 的 Q16.16 值, 输出位移的 Q16.16 值)，首项 (0,0) 对应 Apple 表的起点。
const POINTS: [(i32, i32); 10] = [
    (0, 0),
    (173056, 35213),
    (1685426, 1549388),
    (4695116, 8920721),
    (8968877, 13052423),
    (11436823, 13944495),
    (13483408, 14085349),
    (14235832, 14085349),
    (14867868, 14085349),
    (15650388, 14085349),
];

pub const LINE_PX: i32 = 24;
pub const WHEEL_MAX_LINES: usize = 10;

static mut SPEED_IDX: usize = 2;
static mut NATURAL: bool = true;
static mut WHEEL_LINES: usize = 3;
static mut RIPPLE: bool = true;

static mut ACC_X: i64 = 0;
static mut ACC_Y: i64 = 0;

pub fn speed_idx() -> usize {
    unsafe { SPEED_IDX.min(SPEED_LABELS.len() - 1) }
}

pub fn speed_label() -> &'static str {
    SPEED_LABELS[speed_idx()]
}

pub fn speed_down() -> bool {
    unsafe {
        if SPEED_IDX > 0 {
            SPEED_IDX -= 1;
            ACC_X = 0;
            ACC_Y = 0;
            crate::persist::save();
            true
        } else {
            false
        }
    }
}

pub fn speed_up() -> bool {
    unsafe {
        if SPEED_IDX + 1 < SPEED_LABELS.len() {
            SPEED_IDX += 1;
            ACC_X = 0;
            ACC_Y = 0;
            crate::persist::save();
            true
        } else {
            false
        }
    }
}

pub fn natural() -> bool {
    unsafe { NATURAL }
}

pub fn toggle_natural() -> bool {
    unsafe {
        NATURAL = !NATURAL;
        crate::persist::save();
        NATURAL
    }
}

pub fn lines() -> usize {
    unsafe { WHEEL_LINES.clamp(1, WHEEL_MAX_LINES) }
}

pub fn lines_label() -> &'static str {
    LINE_LABELS[lines() - 1]
}

pub fn lines_down() -> bool {
    unsafe {
        if WHEEL_LINES > 1 {
            WHEEL_LINES -= 1;
            crate::persist::save();
            true
        } else {
            false
        }
    }
}

pub fn lines_up() -> bool {
    unsafe {
        if WHEEL_LINES < WHEEL_MAX_LINES {
            WHEEL_LINES += 1;
            crate::persist::save();
            true
        } else {
            false
        }
    }
}

pub fn ripple_enabled() -> bool {
    unsafe { RIPPLE }
}

pub fn toggle_ripple() -> bool {
    unsafe {
        RIPPLE = !RIPPLE;
        crate::persist::save();
        RIPPLE
    }
}

/// 由持久化配置盘在启动时恢复，不再触发保存。
pub fn set_state(speed: usize, natural: bool, lines: usize, ripple: bool) {
    unsafe {
        SPEED_IDX = speed.min(SPEED_LABELS.len() - 1);
        NATURAL = natural;
        WHEEL_LINES = lines.clamp(1, WHEEL_MAX_LINES);
        RIPPLE = ripple;
        ACC_X = 0;
        ACC_Y = 0;
    }
}

/// 把 PS/2 滚轮的有符号刻度（正 = 向上/远离用户）转换为滚动偏移增量。
/// 自然滚动（macOS 默认）：滚轮向上 = 内容向上移动（查看更下面）。
pub fn wheel_delta(z: i32) -> i32 {
    let step = lines() as i32 * LINE_PX;
    if natural() {
        z * step
    } else {
        -z * step
    }
}

fn isqrt64(v: i64) -> i64 {
    if v <= 0 {
        return 0;
    }
    let mut x = v;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + v / x) / 2;
    }
    x
}

fn speed_q16() -> i64 {
    SPEED_Q16[speed_idx()]
}

/// 按 Apple 默认表把相对位移换算为指针位移，保留小数结余跨事件累积。
pub fn accel(dx: i32, dy: i32) -> (i32, i32) {
    if dx == 0 && dy == 0 {
        return (0, 0);
    }
    let dx64 = dx as i64;
    let dy64 = dy as i64;
    let v = isqrt64(dx64 * dx64 + dy64 * dy64).max(1);
    let vq = v << 16;
    let last = POINTS.len() - 1;
    let yq: i64;
    if vq >= POINTS[last].0 as i64 {
        yq = POINTS[last].1 as i64;
    } else {
        let mut i = 1;
        while i < last && vq > POINTS[i].0 as i64 {
            i += 1;
        }
        let (x0, y0) = (POINTS[i - 1].0 as i64, POINTS[i - 1].1 as i64);
        let (x1, y1) = (POINTS[i].0 as i64, POINTS[i].1 as i64);
        yq = y0 + (y1 - y0) * (vq - x0) / (x1 - x0);
    }
    // gain = 曲线输出 / 事件速度，Q16.16；再乘用户速度倍率。
    let gain = ((yq << 16) / vq) * speed_q16() >> 16;
    unsafe {
        let ox = dx64 * gain + ACC_X;
        let oy = dy64 * gain + ACC_Y;
        let ix = (ox >> 16) as i32;
        let iy = (oy >> 16) as i32;
        ACC_X = ox - ((ix as i64) << 16);
        ACC_Y = oy - ((iy as i64) << 16);
        (ix, iy)
    }
}

/// 绝对坐标注入或速度切换后清掉笔误余数，保证下一次相对移动从整数像素开始。
pub fn reset_frac() {
    unsafe {
        ACC_X = 0;
        ACC_Y = 0;
    }
}
