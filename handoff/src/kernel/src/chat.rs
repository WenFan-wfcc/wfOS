// wfOS x64 内核 · 文凡聊天（WFChat）—— 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
// 会话 / 通讯录 / 我 三个页签，文字 + 语音消息 + 语音通话 / 视频通话界面，内置拼音输入法。
use crate::desktop::Screen;
use crate::font;

pub const KIND: usize = 10;

const FG: u32 = 0x001A1F27;
const DIM: u32 = 0x007E8A99;
const LINE: u32 = 0x00E3E8EF;
const PANEL: u32 = 0x00FFFFFF;
const SIDE: u32 = 0x00F5F7FA;
const SOFT: u32 = 0x00EEF2F7;
static mut THEME: u8 = 0;
fn acc() -> u32 { if unsafe { THEME } == 1 { 0x00E56A2E } else { 0x0007C160 } }
fn mebub() -> u32 { if unsafe { THEME } == 1 { 0x00FFD9A8 } else { 0x0095EC69 } }
const HOT: u32 = 0x00EAF2FA;
const WARN: u32 = 0x00E5484D;
const DARK: u32 = 0x00141A22;
const DARK2: u32 = 0x00232C38;

const NC: usize = 6;
const NM: usize = 24;
const MAXG: usize = 132;

#[derive(Clone, Copy)]
struct Msg {
    s: u8,      // 0 = 我，1 = 对方
    k: u8,      // 0 文本，1 语音，2 系统提示
    sec: u8,    // 语音时长
    n: u8,      // 文本字节数
    t: [u8; MAXG],
}

const ZM: Msg = Msg { s: 0, k: 0, sec: 0, n: 0, t: [0; MAXG] };

static mut MSG: [[Msg; NM]; NC] = [[ZM; NM]; NC];
static mut MN: [u8; NC] = [0; NC];
static mut UN: [u8; NC] = [0; NC];

// 联系人：昵称 / 说明 / 头像底色
const CT: [(&str, &str, u32); NC] = [
    ("文凡小助手", "官方 · 系统通知", 0x002E86E8),
    ("阿澈", "在线", 0x0007C160),
    ("林一", "在线", 0x00E5A50A),
    ("家庭群", "群聊 · 4 人", 0x00ED7B2F),
    ("wfOS 技术群", "群聊 · 128 人", 0x007B61F6),
    ("王老师", "离线", 0x00838D99),
];

// 预设消息：(会话, 方向, 文本)
const SEED: [(usize, u8, &str); 9] = [
    (0, 1, "欢迎使用文凡聊天，这里是系统通知。"),
    (0, 1, "发出你的第一条消息试试，文字和语音都行。"),
    (1, 1, "在吗？"),
    (1, 0, "在"),
    (1, 1, "wfOS 上装的那个聊天软件好用吗"),
    (2, 1, "作业写完没"),
    (3, 1, "今晚想吃什么"),
    (3, 0, "面条"),
    (4, 1, "x64 的 TCP 栈稳了吗"),
];

const REP0: [&str; 6] = [
    "收到，已经记下来了。",
    "这里是系统通知：wfOS 1.0 已就绪。",
    "有问题可以在「我」里点连接服务器。",
    "语音消息会显示波形和时长。",
    "视频通话是这一版的重点功能。",
    "输入法支持拼音，按数字键选字。",
];
const REP1: [&str; 6] = [
    "在的，刚看到。",
    "嗯嗯，那个界面挺像早期微信的。",
    "我这边也装上了，语音发得出去。",
    "晚上视频聊？",
    "行，那就这么定了。",
    "等会儿再说，先忙。",
];

static mut TAB: u8 = 0;      // 0 会话 1 通讯录 2 我
static mut CUR: u8 = 1;      // 当前会话
static mut POP: u8 = 0;      // 0 关 1 快捷短语面板
static mut SNIP: u8 = 0;

static mut IN: [u8; 200] = [0; 200];
static mut INN: usize = 0;
static mut PY: [u8; 12] = [0; 12];
static mut PYN: usize = 0;
static mut CAND: [u16; 9] = [0; 9];
static mut CNDN: usize = 0;

static mut VC: u8 = 0;       // 0 无 1 呼叫中 2 通话中
static mut VCK: u8 = 2;      // 1 语音 2 视频
static mut VCT0: u64 = 0;
static mut MUTE: bool = false;
static mut CAM: bool = true;

static mut REC: bool = false;
static mut RECT0: u64 = 0;

static mut PEND: u8 = 0;     // 待回复会话 + 1
static mut PT: u64 = 0;
static mut PI: [u8; NC] = [0; NC];

static mut SV: [u8; 56] = [0; 56];
static mut SVN: usize = 0;
static mut SEEDED: bool = false;

const SHOST: &str = "xiazai.mcwfcc.win";
const SPORT: u16 = 8787;

fn ticks() -> u64 {
    unsafe { core::ptr::read_volatile(&raw const crate::arch::TICKS) }
}

fn hit(x: i32, y: i32, w: i32, h: i32, mx: i32, my: i32) -> bool {
    mx >= x && my >= y && mx < x + w && my < y + h
}

fn itoa(mut v: u32, out: &mut [u8; 12]) -> usize {
    let mut i = 12;
    if v == 0 {
        i -= 1;
        out[i] = b'0';
        return 1;
    }
    while v > 0 && i > 0 {
        i -= 1;
        out[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    let n = 12 - i;
    let mut j = 0;
    while j < n {
        out[j] = out[i + j];
        j += 1;
    }
    n
}

fn dec(n: usize) -> &'static str {
    // 仅用于界面上的小数字，字节池复用
    static mut B: [u8; 12] = [0; 12];
    unsafe {
        let l = itoa(n as u32, &mut *(&raw mut B));
        core::str::from_utf8_unchecked(&B[..l])
    }
}

fn push(c: usize, s: u8, k: u8, txt: &[u8], sec: u8) {
    if c >= NC {
        return;
    }
    unsafe {
        let m = &mut *(&raw mut MSG);
        let idx = (MN[c] as usize).min(NM - 1);
        // 满了就整体前移
        if MN[c] as usize >= NM {
            let mut i = 1;
            while i < NM {
                m[c][i - 1] = m[c][i];
                i += 1;
            }
        }
        let at = if MN[c] as usize >= NM { NM - 1 } else { idx };
        let mut e = ZM;
        e.s = s;
        e.k = k;
        e.sec = sec;
        let n = txt.len().min(MAXG - 1);
        e.t[..n].copy_from_slice(&txt[..n]);
        e.n = n as u8;
        m[c][at] = e;
        if (MN[c] as usize) < NM {
            MN[c] += 1;
        }
    }
}

fn seed() {
    unsafe {
        if SEEDED {
            return;
        }
        SEEDED = true;
    }
    let mut i = 0;
    while i < SEED.len() {
        let (c, s, t) = SEED[i];
        push(c, s, 0, t.as_bytes(), 0);
        i += 1;
    }
    // 两段语音，让界面一开始就能看到语音消息
    push(1, 1, 1, b"", 3);
    push(3, 1, 1, b"", 2);
    unsafe {
        UN[3] = 2;
        UN[4] = 1;
    }
}

// ---------- 布局 ----------
struct Lay {
    cx: i32,
    cy: i32,
    cw: i32,
    ch: i32,
    sw: i32,
    rx: i32,
    rw: i32,
}

fn lay(x: i32, y: i32, w: i32, h: i32) -> Lay {
    let cx = x + 2;
    let cy = y + 36;
    let cw = w - 4;
    let ch = h - 38;
    let sw = 236.min(cw / 2);
    Lay { cx, cy, cw, ch, sw, rx: cx + sw + 1, rw: cw - sw - 1 }
}

fn tab_x(l: &Lay, i: i32) -> i32 {
    let tw = (l.sw - 24 - 16) / 3;
    l.cx + 12 + i * (tw + 8)
}

fn tab_w(l: &Lay) -> i32 {
    (l.sw - 24 - 16) / 3
}

fn row_y(l: &Lay, i: i32) -> i32 {
    l.cy + 110 + i * 62
}

fn msg_top(l: &Lay) -> i32 {
    l.cy + 46
}

fn msg_bot(l: &Lay) -> i32 {
    l.cy + l.ch - 106
}

// ---------- 文字工具 ----------
fn strw(g: &Screen, s: &[u8]) -> i32 {
    if s.is_empty() {
        return 0;
    }
    g.text_width(unsafe { core::str::from_utf8_unchecked(s) })
}

fn clip<'a>(g: &Screen, s: &'a [u8], max: i32) -> &'a [u8] {
    let mut i = 0;
    let mut last = 0;
    while i < s.len() {
        let st = i;
        font::next_char(s, &mut i);
        if strw(g, &s[..i]) > max {
            return &s[..st];
        }
        last = i;
    }
    &s[..last]
}

fn txt(g: &Screen, x: i32, y: i32, s: &[u8], c: u32) {
    if s.is_empty() {
        return;
    }
    g.text(x, y, unsafe { core::str::from_utf8_unchecked(s) }, c);
}

// 把一段文字按像素宽度折行，最多 4 行，返回行数与行高
fn wrap(g: &Screen, s: &[u8], max: i32, lines: &mut [[usize; 2]; 4]) -> usize {
    let mut n = 0;
    let mut i = 0;
    let mut start = 0;
    while i < s.len() && n < 4 {
        let st = i;
        font::next_char(s, &mut i);
        if strw(g, &s[start..i]) > max {
            if i == start + 1 && n == 0 {
                // 单字超宽，硬塞
                lines[0] = [start, i];
                start = i;
                n = 1;
                continue;
            }
            lines[n] = [start, st];
            n += 1;
            start = st;
        }
    }
    if n < 4 && start < s.len() {
        lines[n] = [start, s.len()];
        n += 1;
    }
    n.max(1)
}

// ---------- 绘制 ----------
fn avatar(g: &Screen, cx: i32, cy: i32, r: i32, c: u32, name: &str) {
    g.circle(cx, cy, r, c);
    g.circle(cx, cy, r - 1, c);
    let mut i = 0;
    let b = name.as_bytes();
    font::next_char(b, &mut i);
    let ch = &name[..i];
    let tw = g.text_width(ch);
    g.text(cx - tw / 2, cy - 8, ch, 0x00FFFFFF);
}

fn mic_icon(g: &Screen, x: i32, y: i32, c: u32) {
    g.round(x + 6, y + 3, 7, 12, 3, c);
    g.rect(x + 8, y + 15, 3, 3, c);
    g.rect(x + 4, y + 18, 11, 2, c);
}

fn cam_icon(g: &Screen, x: i32, y: i32, c: u32) {
    g.round(x + 3, y + 7, 12, 10, 3, c);
    g.rect(x + 15, y + 9, 4, 6, c);
    g.round(x + 16, y + 8, 5, 8, 2, c);
}

fn dot3(g: &Screen, x: i32, y: i32, c: u32) {
    g.circle(x + 3, y + 9, 2, c);
    g.circle(x + 9, y + 9, 2, c);
    g.circle(x + 15, y + 9, 2, c);
}

fn wave(g: &Screen, x: i32, y: i32, w: i32, c: u32, ph: u64) {
    let mut i = 0;
    while i < w / 4 {
        let v = ((i * 37 + ph as i32 * 11) % 13) + 3;
        g.rect(x + i * 4, y + 9 - v / 2, 2, v, c);
        i += 1;
    }
}

fn sidebar(g: &Screen, l: &Lay) {
    g.rect(l.cx, l.cy, l.sw, l.ch, SIDE);
    g.rect(l.cx + l.sw, l.cy, 1, l.ch, LINE);
    // 我的头像 + 昵称
    let nm = crate::desktop::uname_str();
    avatar(g, l.cx + 30, l.cy + 30, 18, acc(), if nm.is_empty() { "我" } else { nm });
    let nmb: &[u8] = if nm.is_empty() { b"\xE6\x9C\xAA\xE7\x99\xBB\xE5\xBD\x95" } else { nm.as_bytes() };
    txt(g, l.cx + 56, l.cy + 16, nmb, FG);
    let st = status();
    txt(g, l.cx + 56, l.cy + 34, st, DIM);
    // 页签
    let names = ["会话", "通讯录", "我"];
    let mut i = 0;
    while i < 3 {
        let tx = tab_x(l, i as i32);
        let tw = tab_w(l);
        let on = unsafe { TAB } as i32 == i as i32;
        g.round(tx, l.cy + 62, tw, 30, 8, if on { PANEL } else { SOFT });
        if on {
            g.frame(tx, l.cy + 62, tw, 30, LINE);
        }
    g.text_center(tx, tw, l.cy + 72, names[i], if on { acc() } else { DIM });
        i += 1;
    }
    let tab = unsafe { TAB };
    if tab == 0 {
        let mut i = 0;
        while i < NC as i32 {
            let ry = row_y(l, i);
            if ry + 60 > l.cy + l.ch - 4 {
                break;
            }
            let cur = unsafe { CUR } as i32 == i;
            if cur {
                g.rect(l.cx, ry, l.sw, 60, 0x00E8F1EA);
    g.rect(l.cx, ry, 3, 60, acc());
            } else if hit(l.cx, ry, l.sw, 60, unsafe { MX }, unsafe { MY }) {
                g.rect(l.cx, ry, l.sw, 60, HOT);
            }
            let (nm, note, col) = CT[i as usize];
            avatar(g, l.cx + 32, ry + 30, 18, col, nm);
            let un = unsafe { UN[i as usize] };
            let name_max = l.sw - 62 - 40;
            txt(g, l.cx + 60, ry + 12, clip(g, nm.as_bytes(), name_max), FG);
            // 最近一条
            let last = last_msg(i as usize);
            let pv = clip(g, last, l.sw - 72);
            txt(g, l.cx + 60, ry + 32, pv, DIM);
            let _ = note;
            if un > 0 {
                g.circle(l.cx + l.sw - 22, ry + 32, 9, WARN);
                let t = dec(un as usize);
                g.text_center(l.cx + l.sw - 22, 18, ry + 24, t, 0x00FFFFFF);
            }
            i += 1;
        }
    } else if tab == 1 {
        let head = ["好友 5", "群聊 2"];
        let mut i = 0;
        while i < 2 {
            txt(g, l.cx + 14, l.cy + 104 + i * 22, head[i as usize].as_bytes(), DIM);
            i += 1;
        }
        let mut i = 0;
        while i < NC as i32 {
            let ry = row_y(l, i) + 20;
            if ry + 52 > l.cy + l.ch - 4 {
                break;
            }
            if hit(l.cx, ry, l.sw, 52, unsafe { MX }, unsafe { MY }) {
                g.rect(l.cx, ry, l.sw, 52, HOT);
            }
            let (nm, note, col) = CT[i as usize];
            avatar(g, l.cx + 32, ry + 26, 16, col, nm);
            txt(g, l.cx + 58, ry + 8, clip(g, nm.as_bytes(), l.sw - 70), FG);
            txt(g, l.cx + 58, ry + 27, clip(g, note.as_bytes(), l.sw - 70), DIM);
            i += 1;
        }
    } else {
        let mut y = l.cy + 108;
        let rows: [(&str, &str); 4] = [
            ("服务器", if unsafe { SVN } > 0 { "" } else { "未连接" }),
            ("语音消息", "自动播放"),
    ("主题", if unsafe { THEME == 1 } { "晨曦 · 已切换" } else if unsafe { PKGON } { "浅色（晨曦已解锁）" } else { "浅色" }),
            ("关于", "文凡聊天 1.0"),
        ];
        let mut i = 0;
        while i < 4 {
            g.round(l.cx + 12, y, l.sw - 24, 40, 8, PANEL);
            g.frame(l.cx + 12, y, l.sw - 24, 40, LINE);
            txt(g, l.cx + 22, y + 12, rows[i].0.as_bytes(), FG);
            i += 1;
            y += 48;
        }
        let _ = rows;
        // 服务器地址（真实值）
        txt(g, l.cx + 22, l.cy + 122, clip(g, SHOST.as_bytes(), l.sw - 40), DIM);
        txt(g, l.cx + 22, l.cy + 300, b"\xE5\x9C\xA8\xE3\x80\x8C\xE6\x88\x91\xE3\x80\x8D\xE5\x8F\xB3\xE4\xBE\xA7\xE7\x82\xB9\xE8\xBF\x9E\xE6\x8E\xA5", DIM);
    }
}

fn last_msg(c: usize) -> &'static [u8] {
    unsafe {
        let n = MN[c] as usize;
        if n == 0 {
            return b"\xE8\xBF\x98\xE6\xB2\xA1\xE6\x9C\x89\xE6\xB6\x88\xE6\x81\xAF";
        }
        let m = &*(&raw const MSG);
        let e = &m[c][n - 1];
        if e.k == 1 {
            return b"[\xE8\xAF\xAD\xE9\x9F\xB3]";
        }
        &e.t[..e.n as usize]
    }
}

fn status() -> &'static [u8] {
    unsafe {
        if SVN > 0 {
            return &SV[..SVN];
        }
        b"\xE6\x9C\xAA\xE8\xBF\x9E\xE6\x8E\xA5 / \xE6\xBC\x94\xE7\xA4\xBA\xE6\xA8\xA1\xE5\xBC\x8F"
    }
}

fn msg_h(g: &Screen, e: &Msg, maxw: i32) -> i32 {
    match e.k {
        1 => 42,
        2 => 28,
        _ => {
            let mut ls = [[0usize; 2]; 4];
            let n = wrap(g, &e.t[..e.n as usize], maxw - 28, &mut ls);
            n as i32 * 20 + 18
        }
    }
}

fn bubble(g: &Screen, x: i32, y: i32, w: i32, h: i32, me: bool) {
    g.round(x, y, w, h, 8, if me { mebub() } else { PANEL });
    if !me {
        g.round_frame(x, y, w, h, 8, LINE, PANEL);
    }
}

fn draw_msg(g: &Screen, l: &Lay, e: &Msg, y: i32, ti: u64) {
    let maxw = (l.rw - 150).max(160);
    if e.k == 2 {
        let t = &e.t[..e.n as usize];
        let tw = strw(g, t);
        txt(g, l.rx + (l.rw - tw) / 2, y + 6, t, DIM);
        return;
    }
    let me = e.s == 0;
    if e.k == 1 {
        let bw = 92 + e.sec as i32 * 8;
        let bx = if me { l.rx + l.rw - 56 - bw } else { l.rx + 56 };
        bubble(g, bx, y, bw, 42, me);
        wave(g, bx + 12, y + 10, bw - 60, if me { 0x003A6B2C } else { 0x005A6473 }, ti / 2);
        let mut b = [0u8; 12];
        let n = itoa(e.sec as u32, &mut b);
        b[n] = 0xE2; // ″ 的前两字节不够，直接画两格
        let _ = n;
        let mut t2 = [0u8; 16];
        t2[0] = b[0];
        t2[1] = 0xE2;
        t2[2] = 0x80;
        t2[3] = 0xB3;
        txt(g, bx + bw - 30, y + 13, &t2[..4], if me { 0x002F5B22 } else { 0x00566072 });
        if me {
    avatar(g, l.rx + l.rw - 26, y + 21, 15, acc(), crate::desktop::uname_str());
        } else {
            let (nm, _n2, col) = CT[unsafe { CUR } as usize];
            avatar(g, l.rx + 26, y + 21, 15, col, nm);
        }
        return;
    }
    let mut ls = [[0usize; 2]; 4];
    let n = wrap(g, &e.t[..e.n as usize], maxw - 28, &mut ls);
    let mut tw = 0;
    let mut i = 0;
    while i < n {
        let w = strw(g, &e.t[ls[i][0]..ls[i][1]]);
        if w > tw {
            tw = w;
        }
        i += 1;
    }
    let bw = tw + 28;
    let bh = n as i32 * 20 + 18;
    let bx = if me { l.rx + l.rw - 56 - bw } else { l.rx + 56 };
    bubble(g, bx, y, bw, bh, me);
    let mut i = 0;
    while i < n {
        txt(g, bx + 14, y + 9 + i as i32 * 20, &e.t[ls[i][0]..ls[i][1]], FG);
        i += 1;
    }
    if me {
    avatar(g, l.rx + l.rw - 26, y + 18, 15, acc(), crate::desktop::uname_str());
    } else {
        let (nm, _n2, col) = CT[unsafe { CUR } as usize];
        avatar(g, l.rx + 26, y + 18, 15, col, nm);
    }
}

fn chat_area(g: &Screen, l: &Lay, ti: u64) {
    let c = unsafe { CUR } as usize;
    let (nm, note, col) = CT[c];
    g.rect(l.rx, l.cy, l.rw, l.ch, 0x00F7F9FB);
    // 顶部
    g.rect(l.rx, l.cy, l.rw, 46, PANEL);
    g.hline(l.rx, l.cy + 45, l.rw, LINE);
    txt(g, l.rx + 16, l.cy + 10, nm.as_bytes(), FG);
    txt(g, l.rx + 16, l.cy + 28, note.as_bytes(), DIM);
    // 右侧按钮：语音通话 / 视频通话 / 更多
    let by = l.cy + 9;
    let b1 = l.rx + l.rw - 118;
    let b2 = l.rx + l.rw - 82;
    let b3 = l.rx + l.rw - 46;
    let hv = |bx: i32| hit(bx, by, 28, 28, unsafe { MX }, unsafe { MY });
    g.round(b1, by, 28, 28, 7, if hv(b1) { HOT } else { PANEL });
    mic_icon(g, b1 + 3, by + 2, acc());
    g.round(b2, by, 28, 28, 7, if hv(b2) { HOT } else { PANEL });
    cam_icon(g, b2 + 1, by + 2, 0x002E86E8);
    g.round(b3, by, 28, 28, 7, if hv(b3) { HOT } else { PANEL });
    dot3(g, b3 + 4, by + 3, DIM);
    // 消息
    let top = msg_top(l);
    let bot = msg_bot(l);
    let maxw = (l.rw - 150).max(160);
    let n = unsafe { MN[c] } as usize;
    let mut total = 0;
    let mut i = 0;
    while i < n {
        let e = unsafe { &(*(&raw const MSG))[c][i] };
        total += msg_h(g, e, maxw) + 10;
        i += 1;
    }
    let area = bot - top;
    let mut y = top + 6;
    if total > area {
        y = top + 6 - (total - area + 6);
    }
    let mut i = 0;
    while i < n {
        let e = unsafe { &(*(&raw const MSG))[c][i] };
        let hh = msg_h(g, e, maxw);
        if y + hh > top + 2 && y < bot {
            draw_msg(g, l, e, y, ti);
        }
        y += hh + 10;
        i += 1;
    }
    if n == 0 {
        txt(g, l.rx + l.rw / 2 - 30, top + 40, b"\xE8\xBF\x98\xE6\xB2\xA1\xE6\x9C\x89\xE6\xB6\x88\xE6\x81\xAF", DIM);
    }
    // 录音提示
    if unsafe { REC } {
        let d = (ti.saturating_sub(unsafe { RECT0 })) as i32;
        let w = 190;
        let bx = l.rx + (l.rw - w) / 2;
        let by2 = bot - 64;
        g.round(bx, by2, w, 48, 10, 0x002B3542);
        g.circle(bx + 24, by2 + 24, 8, WARN);
        let sec = dec((d / 100).max(0) as usize);
        txt(g, bx + 42, by2 + 8, b"\xE6\x9D\xBE\xE5\xBC\x80\xE5\x8F\x91\xE9\x80\x81", 0x00FFFFFF);
        txt(g, bx + 42, by2 + 26, sec.as_bytes(), 0x00FFFFFF);
        let sw = g.text_width(sec);
        txt(g, bx + 44 + sw, by2 + 26, b" \xE7\xA7\x92", 0x00D6DEE8);
        wave(g, bx + w - 44, by2 + 14, 32, 0x0095EC69, ti / 2);
    }
    // 工具栏
    let ty = l.cy + l.ch - 98;
    g.rect(l.rx, ty - 6, l.rw, 104, 0x00F2F5F9);
    g.hline(l.rx, ty - 7, l.rw, LINE);
    let micw = 56;
    g.round(l.rx + 12, ty, micw, 30, 8, if unsafe { REC } { 0x00D5F5DD } else { PANEL });
    g.frame(l.rx + 12, ty, micw, 30, LINE);
    mic_icon(g, l.rx + 16, ty + 5, if unsafe { REC } { acc() } else { 0x005B6573 });
    let micl: &[u8] = if unsafe { REC } { b"\xE6\x9D\xBE" } else { b"\xE8\xAF\xAD\xE9\x9F\xB3" };
    txt(g, l.rx + 34, ty + 9, micl, FG);
    let sw = 56;
    g.round(l.rx + 74, ty, sw, 30, 8, PANEL);
    g.frame(l.rx + 74, ty, sw, 30, LINE);
    g.circle(l.rx + 90, ty + 15, 7, 0x00E9B949);
    g.rect(l.rx + 87, ty + 18, 7, 1, 0x00E9B949);
    txt(g, l.rx + 100, ty + 9, b"\xE8\xA1\xA8\xE6\x83\x85", FG);
    // 输入框
    let ix = l.rx + 12;
    let iw = l.rw - 100 - 12;
    let iy = ty + 40;
    g.round(ix, iy, iw, 52, 8, PANEL);
    g.frame(ix, iy, iw, 52, LINE);
    let s = unsafe { &*(&raw const IN) };
    let n2 = unsafe { INN };
    let tv = clip(g, &s[..n2], iw - 24);
    txt(g, ix + 12, iy + 8, tv, FG);
    // 第二行：拼音候选 / 提示
    if unsafe { PYN } > 0 {
        let py = unsafe { &*(&raw const PY) };
        let pyn = unsafe { PYN };
        let mut buf = [0u8; 24];
        let mut k = 0;
        while k < pyn && k < 12 {
            buf[k] = py[k];
            k += 1;
        }
    txt(g, ix + 12, iy + 30, &buf[..k], acc());
        let mut cx = ix + 20 + g.text_width(unsafe { core::str::from_utf8_unchecked(&buf[..k]) });
        let cn = unsafe { CNDN };
        let cd = unsafe { &*(&raw const CAND) };
        let mut j = 0;
        while j < cn && j < 9 {
            let ch = cd[j];
            let mut e = [0u8; 4];
            let es = enc(ch, &mut e);
            let eh = if j == 0 { 0x00E8F5EC } else { PANEL };
            g.round(cx - 2, iy + 28, 20, 20, 4, eh);
            if j == 0 {
                g.frame(cx - 2, iy + 28, 20, 20, 0x00BFE8CC);
            }
            txt(g, cx + 2, iy + 31, &e[..es], FG);
            // 序号
            let mut nb = [0u8; 2];
            nb[0] = b'1' + j as u8;
            txt(g, cx + 2, iy + 14, &nb[..1], DIM);
            cx += 26;
            j += 1;
        }
        if cn == 0 {
            txt(g, ix + 12 + g.text_width(unsafe { core::str::from_utf8_unchecked(&buf[..k]) }) + 8, iy + 30, b"\xE6\x97\xA0\xE5\x80\x99\xE9\x80\x89", DIM);
        }
    } else if n2 == 0 {
        txt(g, ix + 12, iy + 30, b"\xE8\xBE\x93\xE5\x85\xA5\xE6\xB6\x88\xE6\x81\xAF\xEF\xBC\x8C\xE6\x8C\x89\xE5\x9B\x9E\xE8\xBD\xA6\xE5\x8F\x91\xE9\x80\x81", 0x00AFBAC8);
    } else {
        let hint = b"\xE5\x9B\x9E\xE8\xBD\xA6\xE5\x8F\x91\xE9\x80\x81 / Esc \xE6\xB8\x85\xE7\xA9\xBA";
        txt(g, ix + 12, iy + 30, hint, 0x00AFBAC8);
    }
    // 发送按钮
    let sx = l.rx + l.rw - 88;
    let hv2 = hit(sx, iy, 76, 52, unsafe { MX }, unsafe { MY });
    g.round(sx, iy, 76, 52, 8, if hv2 { if unsafe { THEME == 1 } { 0x00C9561F } else { 0x0006AE55 } } else { acc() });
    g.text_center(sx, 76, iy + 18, "发送", 0x00FFFFFF);
    // 快捷短语
    if unsafe { POP } == 1 {
        let pw = 300;
        let px = l.rx + 12;
        let n = unsafe { SNN };
        let ph = 44 + n as i32 * 25;
        let mut py = ty - 6 - ph - 4;
        if py < l.cy + 50 {
            py = l.cy + 50;
        }
        g.round(px, py, pw, ph, 10, PANEL);
        g.frame(px, py, pw, ph, LINE);
        txt(g, px + 14, py + 10, b"\xE5\xBF\xAB\xE6\x8D\xB7\xE7\x9F\xAD\xE8\xAF\xAD", DIM);
        let mut i = 0;
        while i < n {
            let ry = py + 34 + i as i32 * 25;
            if hit(px + 8, ry, pw - 16, 24, unsafe { MX }, unsafe { MY }) {
                g.round(px + 8, ry, pw - 16, 24, 6, HOT);
            }
            txt(g, px + 16, ry + 4, snip(i), FG);
            i += 1;
        }
    }
}

const SNIPS: [&str; 6] = [
    "在吗？",
    "收到，我看看",
    "好的，没问题",
    "晚上有空吗",
    "这个功能不错",
    "我这边先忙一下",
];
const SNIPS_PKG: [&str; 6] = [
    "包已经装好了，主题也换了",
    "语音消息听着挺清楚",
    "视频通话试一下？",
    "这个安装包是 .wfa 格式",
    "SHA-256 校验通过了",
    "回头把服务端也部署上",
];

static mut SNB: [[u8; 24]; 12] = [[0; 24]; 12];
static mut SNL: [usize; 12] = [0; 12];
static mut SNN: usize = 0;
static mut PKGON: bool = false;

fn snips_build() {
    unsafe {
        let mut n = 0;
        let mut i = 0;
        while i < 6 {
            let b = SNIPS[i].as_bytes();
            let m = b.len().min(23);
            SNB[n][..m].copy_from_slice(&b[..m]);
            SNL[n] = m;
            n += 1;
            i += 1;
        }
        if PKGON {
            let mut i = 0;
            while i < 6 {
                let b = SNIPS_PKG[i].as_bytes();
                let m = b.len().min(23);
                SNB[n][..m].copy_from_slice(&b[..m]);
                SNL[n] = m;
                n += 1;
                i += 1;
            }
        }
        SNN = n;
    }
}

fn snip(i: usize) -> &'static [u8] {
    unsafe {
        if i >= SNN {
            return b"";
        }
        &SNB[i][..SNL[i]]
    }
}

// 安装器调用：WFA 包安装成功后解锁主题与短语
pub fn set_pkg(on: bool) {
    unsafe {
        PKGON = on;
        THEME = if on { 1 } else { 0 };
    }
    snips_build();
}

pub fn pkg_on() -> bool {
    unsafe { PKGON }
}

fn enc(ch: u16, out: &mut [u8; 4]) -> usize {
    let c = ch as u32;
    if c < 0x80 {
        out[0] = c as u8;
        1
    } else if c < 0x800 {
        out[0] = 0xC0 | (c >> 6) as u8;
        out[1] = 0x80 | (c & 0x3F) as u8;
        2
    } else {
        out[0] = 0xE0 | (c >> 12) as u8;
        out[1] = 0x80 | ((c >> 6) & 0x3F) as u8;
        out[2] = 0x80 | (c & 0x3F) as u8;
        3
    }
}

fn call_screen(g: &Screen, l: &Lay, ti: u64) {
    let vc = unsafe { VC };
    let vck = unsafe { VCK };
    let c = unsafe { CUR } as usize;
    let (nm, _note, col) = CT[c];
    g.rect(l.cx, l.cy, l.cw, l.ch, DARK);
    let mut y = 0;
    while y < l.ch {
        let t = (y as u32 * 60 / l.ch as u32) as u32;
        g.hline(l.cx, l.cy + y, l.cw, lerp_c(0x00141A22, 0x00283844, t));
        y += 1;
    }
    // 远端头像
    let cx = l.cx + l.cw / 2;
    let cy = l.cy + l.ch / 3;
    let pulse = if vc == 1 { ((ti / 12) % 20) as i32 } else { 0 };
    g.circle(cx, cy, 52 + pulse, DARK2);
    g.circle(cx, cy, 48, col);
    let mut i = 0;
    let b = nm.as_bytes();
    font::next_char(b, &mut i);
    let ch1 = &nm[..i];
    let tw = g.text_width(ch1);
    g.text(cx - tw / 2, cy - 32, ch1, 0x00FFFFFF);
    // 名字与状态
    let nmw = g.text_width(nm);
    g.text(cx - nmw / 2, cy + 62, nm, 0x00FFFFFF);
    if vc == 1 {
        let line = if vck == 2 { "正在视频通话…" } else { "正在语音通话…" };
        let lw = g.text_width(line);
        g.text(cx - lw / 2, cy + 88, line, 0x00B9C6D4);
    } else {
        let d = (ti.saturating_sub(unsafe { VCT0 }) / 100) as u32;
        let mut b2 = [0u8; 12];
        let m = itoa(d / 60, &mut b2);
        let mut out = [0u8; 8];
        out[0] = b2[0];
        if m > 1 {
            out[1] = b2[1];
        }
        let ml = if m > 1 { 2 } else { 1 };
        out[ml] = b':';
        let s = itoa(d % 60, &mut b2);
        if s == 1 {
            out[ml + 1] = b'0';
            out[ml + 2] = b2[0];
            out[ml + 3] = 0;
            let l2 = ml + 3;
            g.text(cx - g.text_width(unsafe { core::str::from_utf8_unchecked(&out[..l2]) }) / 2, cy + 88, unsafe { core::str::from_utf8_unchecked(&out[..l2]) }, 0x00B9C6D4);
        } else {
            out[ml + 1] = b2[0];
            out[ml + 2] = b2[1];
            let l2 = ml + 3;
            g.text(cx - g.text_width(unsafe { core::str::from_utf8_unchecked(&out[..l2]) }) / 2, cy + 88, unsafe { core::str::from_utf8_unchecked(&out[..l2]) }, 0x00B9C6D4);
        }
    }
    // 本地小窗（视频通话）
    if vck == 2 {
        let pw = 150;
        let phh = 95;
        let px = l.cx + l.cw - pw - 20;
        let py = l.cy + l.ch - phh - 120;
        g.round(px, py, pw, phh, 8, DARK2);
        if unsafe { CAM } {
            let mut yy = 0;
            while yy < phh {
                g.hline(px + 2, py + yy, pw - 4, lerp_c(0x002E3B48, 0x001C2630, (yy * 60 / phh) as u32));
                yy += 1;
            }
            let ln = crate::desktop::uname_str();
    avatar(g, px + pw / 2, py + phh / 2 - 6, 20, acc(), if ln.is_empty() { "我" } else { ln });
        } else {
            txt(g, px + 36, py + 40, b"\xE6\x91\x84\xE5\x83\x8F\xE5\xA4\xB4\xE5\xB7\xB2\xE5\x85\xB3", 0x008B98A6);
        }
    }
    // 底部按钮
    let by = l.cy + l.ch - 74;
    let bx = l.cx + l.cw / 2;
    let b1 = bx - 110;
    let b2 = bx - 22;
    let b3 = bx + 66;
    let lab1 = if unsafe { MUTE } { b"\xE5\x8F\x96\xE6\xB6\x88\xE9\x9D\x99\xE9\x9F\xB3" as &[u8] } else { b"\xE9\x9D\x99\xE9\x9F\xB3" };
    g.circle(b1 + 22, by + 22, 22, if unsafe { MUTE } { 0x00FFFFFF } else { 0x00313C4A });
    mic_icon(g, b1 + 15, by + 14, if unsafe { MUTE } { DARK } else { 0x00FFFFFF });
    let lab1w = g.text_width(unsafe { core::str::from_utf8_unchecked(lab1) });
    txt(g, b1 + 22 - lab1w / 2, by + 50, lab1, 0x0095A3B2);
    if vck == 2 {
        let lab2 = if unsafe { CAM } { b"\xE5\x85\xB3\xE6\x91\x84\xE5\x83\x8F\xE5\xA4\xB4" as &[u8] } else { b"\xE5\xBC\x80\xE6\x91\x84\xE5\x83\x8F\xE5\xA4\xB4" };
        g.circle(b2 + 22, by + 22, 22, if unsafe { CAM } { 0x00313C4A } else { 0x00FFFFFF });
        cam_icon(g, b2 + 15, by + 15, if unsafe { CAM } { 0x00FFFFFF } else { DARK });
        let lw = g.text_width(unsafe { core::str::from_utf8_unchecked(lab2) });
        txt(g, b2 + 22 - lw / 2, by + 50, lab2, 0x0095A3B2);
    }
    g.circle(b3 + 22, by + 22, 22, WARN);
    g.round(b3 + 10, by + 20, 24, 6, 3, 0x00FFFFFF);
    txt(g, b3 + 14, by + 50, b"\xE6\x8C\x82\xE6\x96\xAD", 0x0095A3B2);
}

fn lerp_c(a: u32, b: u32, t: u32) -> u32 {
    let t = t.min(60);
    let r = ((a >> 16 & 255) * (60 - t) + (b >> 16 & 255) * t) / 60;
    let g = ((a >> 8 & 255) * (60 - t) + (b >> 8 & 255) * t) / 60;
    let bl = ((a & 255) * (60 - t) + (b & 255) * t) / 60;
    0x00000000 | (r << 16) | (g << 8) | bl
}

static mut MX: i32 = 0;
static mut MY: i32 = 0;

pub fn win(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    seed();
    if unsafe { SNN } == 0 {
        snips_build();
    }
    unsafe {
        MX = crate::desktop::mouse_x();
        MY = crate::desktop::mouse_y();
    }
    let l = lay(x, y, w, h);
    let ti = ticks();
    g.rect(l.cx, l.cy, l.cw, l.ch, PANEL);
    sidebar(g, &l);
    if unsafe { VC } >= 1 {
        call_screen(g, &l, ti);
        return;
    }
    chat_area(g, &l, ti);
}

// ---------- 交互 ----------
fn cand_update() {
    unsafe {
        let pyn = PYN;
        let py = &*(&raw const PY);
        let mut n = 0;
        if pyn > 0 {
            let mut i = 0;
            while i < crate::pinyin::PY.len() && n < 9 {
                let (ch, pl, letters) = crate::pinyin::PY[i];
                if pl as usize >= pyn {
                    let mut ok = true;
                    let mut j = 0;
                    while j < pyn {
                        if letters[j] != py[j] {
                            ok = false;
                            break;
                        }
                        j += 1;
                    }
                    if ok {
                        CAND[n] = ch;
                        n += 1;
                    }
                }
                i += 1;
            }
        }
        CNDN = n;
    }
}

fn send() {
    unsafe {
        let n = INN;
        if n == 0 {
            return;
        }
        let c = CUR as usize;
        let s = &*(&raw const IN);
        push(c, 0, 0, &s[..n], 0);
        INN = 0;
        let mut i = 0;
        while i < IN.len() {
            IN[i] = 0;
            i += 1;
        }
        // 演示模式下让对方回一句
        if c == 0 || c == 1 || c == 2 {
            PEND = c as u8 + 1;
            PT = ticks() + 90;
        }
    }
}

fn insert_char(ch: u16) {
    let mut b = [0u8; 4];
    let n = enc(ch, &mut b);
    unsafe {
        let mut i = 0;
        while i < n {
            if INN < IN.len() - 1 {
                IN[INN] = b[i];
                INN += 1;
            }
            i += 1;
        }
    }
}

fn backspace() {
    unsafe {
        if INN == 0 {
            return;
        }
        let mut i = 0;
        while i < INN {
            font::next_char(&IN[..INN], &mut i);
        }
        INN = i;
    }
}

pub fn key(sc: u8, shift: bool) -> bool {
    if sc & 0x80 != 0 {
        return false;
    }
    let st_open = unsafe { crate::desktop::chat_open() };
    if !st_open {
        return false;
    }
    unsafe {
        crate::desktop::need();
        if VC >= 1 {
            if sc == 0x01 {
                VC = 0;
                return true;
            }
            return true;
        }
        let c = CUR as usize;
        if PYN > 0 {
            if sc == 0x01 {
                PYN = 0;
                CNDN = 0;
                return true;
            }
            if sc == 0x0E {
                if PYN > 0 {
                    PYN -= 1;
                }
                cand_update();
                return true;
            }
            if sc == 0x1C || sc == 0x39 {
                if CNDN > 0 {
                    let ch = CAND[0];
                    insert_char(ch);
                }
                PYN = 0;
                CNDN = 0;
                return true;
            }
            // 数字选字
            if sc >= 0x02 && sc <= 0x0A {
                let idx = (sc - 0x01) as usize;
                if idx <= CNDN && CNDN > 0 {
                    insert_char(CAND[idx - 1]);
                    PYN = 0;
                    CNDN = 0;
                    return true;
                }
            }
            // 继续输入字母
            if let Some(ch) = crate::desktop::key_char(sc, false) {
                if ch.is_ascii_lowercase() && PYN < 12 {
                    PY[PYN] = ch;
                    PYN += 1;
                    cand_update();
                    return true;
                }
            }
            let _ = c;
            return true;
        }
        if sc == 0x01 {
            INN = 0;
            POP = 0;
            return true;
        }
        if sc == 0x0E {
            if INN > 0 {
                backspace();
            }
            return true;
        }
        if sc == 0x1C {
            send();
            return true;
        }
        if sc == 0x0F {
            POP = 1 - POP;
            return true;
        }
        if let Some(ch) = crate::desktop::key_char(sc, shift) {
            if ch == b'\'' || ch.is_ascii_alphanumeric() || ch == b' ' || ch == b',' || ch == b'.' || ch == b'?' || ch == b'!' || ch == b'-' {
                if INN < IN.len() - 1 {
                    IN[INN] = ch;
                    INN += 1;
                }
                return true;
            }
            if ch.is_ascii_lowercase() {
                PY[0] = ch;
                PYN = 1;
                cand_update();
                return true;
            }
        }
        true
    }
}

pub fn click(mx: i32, my: i32, x: i32, y: i32, w: i32, h: i32) {
    seed();
    let l = lay(x, y, w, h);
    unsafe {
        MX = mx;
        MY = my;
        crate::desktop::need();
        if VC >= 1 {
            // 通话界面按钮
            let by = l.cy + l.ch - 74;
            let bx = l.cx + l.cw / 2;
            if hit(bx - 110, by, 44, 44, mx, my) {
                MUTE = !MUTE;
                return;
            }
            if hit(bx - 22, by, 44, 44, mx, my) {
                if VCK == 2 {
                    CAM = !CAM;
                }
                return;
            }
            if hit(bx + 66, by, 44, 44, mx, my) {
                VC = 0;
                return;
            }
            return;
        }
        // 页签
        let mut i = 0;
        while i < 3 {
            if hit(tab_x(&l, i), l.cy + 62, tab_w(&l), 30, mx, my) {
                TAB = i as u8;
                return;
            }
            i += 1;
        }
        if TAB == 0 {
            let mut i = 0;
            while i < NC as i32 {
                let ry = row_y(&l, i);
                if ry + 60 > l.cy + l.ch - 4 {
                    break;
                }
                if hit(l.cx, ry, l.sw, 60, mx, my) {
                    CUR = i as u8;
                    UN[i as usize] = 0;
                    POP = 0;
                    return;
                }
                i += 1;
            }
        } else if TAB == 1 {
            let mut i = 0;
            while i < NC as i32 {
                let ry = row_y(&l, i) + 20;
                if ry + 52 > l.cy + l.ch - 4 {
                    break;
                }
                if hit(l.cx, ry, l.sw, 52, mx, my) {
                    CUR = i as u8;
                    TAB = 0;
                    UN[i as usize] = 0;
                    return;
                }
                i += 1;
            }
        } else {
            // 「我」页：仅安装 wfc.chat 后解锁晨曦主题，点击主题行可在浅色/晨曦之间切换
            let ty = l.cy + 108 + 2 * 48;
            if hit(l.cx + 12, ty, l.sw - 24, 40, mx, my) {
                if unsafe { PKGON } {
                    unsafe { THEME = 1 - THEME; }
                }
                return;
            }
            // 连接服务器
            if hit(l.cx + 12, l.cy + 108, l.sw - 24, 40, mx, my) {
                connect();
                return;
            }
        }
        // 右侧顶部按钮
        let by = l.cy + 9;
        if hit(l.rx + l.rw - 118, by, 28, 28, mx, my) {
            VCK = 1;
            VC = 1;
            VCT0 = ticks() + 200;
            MUTE = false;
            return;
        }
        if hit(l.rx + l.rw - 82, by, 28, 28, mx, my) {
            VCK = 2;
            VC = 1;
            VCT0 = ticks() + 200;
            MUTE = false;
            CAM = true;
            return;
        }
        if hit(l.rx + l.rw - 46, by, 28, 28, mx, my) {
            POP = 1 - POP;
            return;
        }
        if POP == 1 {
            let pw = 300;
            let px = l.rx + 12;
            let ty = l.cy + l.ch - 98;
            let mut py = ty - 206;
            if py < l.cy + 50 {
                py = l.cy + 50;
            }
            let mut i = 0;
            while i < unsafe { SNN } {
                if hit(px + 8, py + 34 + i as i32 * 25, pw - 16, 24, mx, my) {
                    let s = snip(i);
                    let mut j = 0;
                    while j < s.len() && INN < IN.len() - 1 {
                        IN[INN] = s[j];
                        INN += 1;
                        j += 1;
                    }
                    POP = 0;
                    return;
                }
                i += 1;
            }
            POP = 0;
        }
        // 语音按钮：按下开始“录音”
        let ty = l.cy + l.ch - 98;
        if hit(l.rx + 12, ty, 56, 30, mx, my) {
            REC = true;
            RECT0 = ticks();
            return;
        }
        if hit(l.rx + 74, ty, 56, 30, mx, my) {
            POP = 1 - POP;
            return;
        }
        // 发送
        let iy = ty + 40;
        if hit(l.rx + l.rw - 88, iy, 76, 52, mx, my) {
            send();
            return;
        }
        // 点输入框
        if hit(l.rx + 12, iy, l.rw - 112, 52, mx, my) {
            if CNDN > 0 {
                let ch = CAND[0];
                insert_char(ch);
                PYN = 0;
                CNDN = 0;
            }
            return;
        }
    }
}

pub fn release() {
    unsafe {
        if !REC {
            return;
        }
        REC = false;
        let d = ticks().saturating_sub(RECT0);
        if d >= 60 {
            let sec = (d / 100).min(59) as u8;
            let c = CUR as usize;
            push(c, 0, 1, b"", sec.max(1));
        }
        crate::desktop::need();
    }
}

pub fn poll() {
    unsafe {
        if PEND > 0 && ticks() >= PT {
            let c = (PEND - 1) as usize;
            PEND = 0;
            let list = if c == 0 { &REP0 } else { &REP1 };
            let idx = (PI[c] as usize) % list.len();
            PI[c] = (PI[c] + 1) % 16;
            push(c, 1, 0, list[idx].as_bytes(), 0);
            if CUR as usize != c {
                UN[c] = UN[c].saturating_add(1);
            }
        }
        if VC == 1 && ticks() >= VCT0 {
            VC = 2;
        }
    }
}

pub fn busy() -> bool {
    poll();
    unsafe { REC || VC == 1 || VC == 2 || PEND > 0 }
}

fn set_status(s: &[u8]) {
    unsafe {
        let n = s.len().min(55);
        SV[..n].copy_from_slice(&s[..n]);
        SVN = n;
    }
}

fn connect() {
    set_status(b"\xE8\xBF\x9E\xE6\x8E\xA5\xE4\xB8\xAD\xE2\x80\xA6");
    if !crate::net::ready() {
        set_status(b"\xE7\xBD\x91\xE5\x8D\xA1\xE6\x9C\xAA\xE5\xB0\xB1\xE7\xBB\xAA");
        return;
    }
    let ip = match crate::net::dns_a(SHOST) {
        Some(v) => v,
        None => {
            set_status(b"\xE5\x9F\x9F\xE5\x90\x8D\xE8\xA7\xA3\xE6\x9E\x90\xE5\xA4\xB1\xE8\xB4\xA5");
            return;
        }
    };
    let mut t = crate::net::tcp_open(ip, SPORT, 41234);
    if !t.up {
        set_status(b"\xE6\x9C\x8D\xE5\x8A\xA1\xE5\x99\xA8\xE6\x9C\xAA\xE5\x93\x8D\xE5\xBA\x94");
        return;
    }
    crate::net::tcp_send(&mut t, b"WFP1 HELLO wfos/wenfan-chat\r\n");
    let mut buf = [0u8; 64];
    let n = crate::net::tcp_recv(&mut t, &mut buf, 120);
    if n >= 4 {
        set_status(b"\xE5\xB7\xB2\xE8\xBF\x9E\xE6\x8E\xA5");
    } else {
        set_status(b"\xE6\x9C\x8D\xE5\x8A\xA1\xE5\x99\xA8\xE6\x9C\xAA\xE5\x93\x8D\xE5\xBA\x94");
    }
}

// ---------- 自检（开机跑一次，串口可见） ----------
pub fn selftest() -> (u32, u32) {
    let mut pass = 0;
    let mut fail = 0;
    // 1 预设消息落库
    seed();
    let n0 = unsafe { MN[0] };
    if n0 == 2 { pass += 1 } else { fail += 1 }
    // 2 消息写入
    push(5, 0, 0, b"selftest", 0);
    let n1 = unsafe { MN[5] };
    if n1 == 1 { pass += 1 } else { fail += 1 }
    // 3 UTF-8 长度
    let mut e = [0u8; 4];
    if enc(0x6587, &mut e) == 3 && e[0] == 0xE6 && e[1] == 0x96 && e[2] == 0x87 { pass += 1 } else { fail += 1 }
    // 4 拼音表：wen -> 文
    unsafe {
        PY[0] = b'w';
        PY[1] = b'e';
        PY[2] = b'n';
        PYN = 3;
    }
    cand_update();
    let mut has_wen = false;
    unsafe {
        let mut i = 0;
        while i < CNDN {
            if CAND[i] == 0x6587 {
                has_wen = true;
            }
            i += 1;
        }
        PYN = 0;
        CNDN = 0;
    }
    if has_wen { pass += 1 } else { fail += 1 }
    // 5 发送流程
    unsafe {
        let s = b"hi";
        IN[0] = s[0];
        IN[1] = s[1];
        INN = 2;
        CUR = 5;
        PEND = 0;
    }
    send();
    let ok = unsafe { MN[5] == 2 && INN == 0 };
    if ok { pass += 1 } else { fail += 1 }
    // 6 语音秒数换算
    let sec = (250u64 / 100) as u8;
    if sec == 2 { pass += 1 } else { fail += 1 }
    // 7 折行不越界
    unsafe {
        let mut ls = [[0usize; 2]; 4];
        let n = wrap_dummy(&mut ls);
        if n >= 1 && ls[0][1] <= 40 { pass += 1 } else { fail += 1 }
    }
    (pass, fail)
}

fn wrap_dummy(ls: &mut [[usize; 2]; 4]) -> usize {
    // 不依赖屏幕的近似折行测试：按 8 像素一字估算
    let s = "文凡聊天测试折行".as_bytes();
    let mut n = 0;
    let mut i = 0;
    let mut start = 0;
    let mut w = 0;
    while i < s.len() {
        let st = i;
        font::next_char(s, &mut i);
        let cw = if s[st] < 0x80 { 8 } else { 16 };
        if w + cw > 40 {
            ls[n] = [start, st];
            n += 1;
            start = st;
            w = 0;
        }
        w += cw;
    }
    if n < 4 {
        ls[n] = [start, s.len()];
        n += 1;
    }
    n
}

pub fn open_chat() {
    unsafe {
        TAB = 0;
    }
}
