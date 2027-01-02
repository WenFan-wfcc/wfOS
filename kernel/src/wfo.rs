// wfOS x64 · WFO 浏览器引擎（自研 HTML 子集解析 / 排版 / 导航，无第三方内核）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::desktop::Screen;
use crate::font;

const INK: u32 = 0x001B_2433;
const SUB: u32 = 0x0060_6E7C;
const LINK: u32 = 0x001A_6FE0;
const CARD: u32 = 0x00F7_FAFD;
const BAR: u32 = 0x001A_6FE0;

const P0: &str = "<h1>Novara</h1><p>WFO 引擎 · 自研排版与自绘 · 不依赖任何现成内核</p><h2>引擎能力</h2><row a=\"文档流排版\" b=\"块级自上而下，行内按字宽换行\"/><row a=\"样式继承\" b=\"标题正文链接继承颜色行高\"/><row a=\"超链接导航\" b=\"点击跳转，可后退与前进\"/><h2>继续浏览</h2><a href=\"engines\">→ 引擎吸收了哪些设计理念</a><a href=\"compat\">→ Windows 软件兼容层</a><a href=\"status\">→ wfOS 2.2 现状与支持</a><a href=\"live\">→ wfo://live 在线拉取</a>";
const P1: &str = "<h1>引擎理念</h1><p>WFO 的代码全部自研，排版模型参考了主流引擎公开的设计思路。</p><row a=\"文档流\" b=\"参考 Blink：块级与行内两类盒\"/><row a=\"样式继承\" b=\"参考 Gecko：父样式向下继承\"/><row a=\"增量重排\" b=\"参考 WebKit：脏区域优先重排\"/><row a=\"分段布局\" b=\"参考 Servo：布局可分段并行\"/><row a=\"自有实现\" b=\"解析器与绘制器为自写代码\"/><row a=\"属性化标签\" b=\"row 卡片由属性生成\"/><h2>边界</h2><p>当前支持标题、段落、卡片、链接、分隔线与滚动，脚本与外部样式表尚未接入。</p><a href=\"start\">→ 返回首页</a>";
const P3: &str = "<h1>wfOS 2.2 现状与支持</h1><p>以下只列实际已验证能力与边界，未完成项不写成已支持。</p><row a=\"已完成\" b=\"配置盘 v3/WFA、NVMe、UHCI Hub、HDA 提示音、UEFI 验签、xHCI 键鼠、WFS 内存盘可写、用户文件持久化\"/><row a=\"第一方应用\" b=\"计算器、记事本（WFS note.txt + 配置盘 LBA1/2 双副本持久化）\"/><row a=\"未完成\" b=\"微信/QQ/WPS/钉钉/抖音未适配、EHCI、BIOS 验签\"/><h2>支持</h2><p>爱发电 wfccpan：ifdian.net/a/wfccpan · B 站：space.bilibili.com/3546867283528001</p><row a=\"下载/源码\" b=\"64.176.222.138 · github.com/WenFan-wfcc/wfOS\"/><a href=\"start\">→ 返回首页</a>";
const P2: &str = "<h1>Windows 软件兼容层</h1><p>系统内置 PE 加载器，可直接运行真实的 Win32 / Win64 程序。</p><row a=\"PE32 / PE64\" b=\"已支持，含重定位与导入表\"/><row a=\"系统库桩\" b=\"143 项，覆盖 kernel32 等\"/><row a=\"注册表\" b=\"26 条 Win10 同代键值\"/><row a=\"浏览器方案\" b=\"兼容层直跑 Windows 版\"/><h2>当前卷内的 PE 程序</h2><exe/><a href=\"run\">→ 通过兼容层启动</a><a href=\"start\">→ 返回首页</a>";

const P4: &str = "<h1>在线拉取</h1><p>尚未拉取远端内容。按 Enter 或点击下面链接通过 HTTPS 获取文本。</p><a href=\"live\">→ 立即拉取</a><a href=\"start\">→ 返回首页</a>";
const PAGES: [&str; 5] = [P0, P1, P2, P3, P4];
const ADDRS: [&str; 5] = ["wfo://start", "wfo://engines", "wfo://compat", "wfo://status", "wfo://live"];

static mut LIVE_BUF: [u8; 1024] = [0; 1024];
static mut LIVE_PAGE: [u8; 3072] = [0; 3072];
static mut LIVE_PLEN: usize = 0;
static mut LIVE_STATE: u8 = 0;
static mut LIVE_N: usize = 0;

const LK0: Lk = Lk { id: 0, x: 0, y: 0, w: 0, h: 0 };

static mut LKS: [Lk; 16] = [LK0; 16];
static mut LN: usize = 0;
static mut CUR: usize = 0;
static mut HIST: [u8; 12] = [0; 12];
static mut HN: usize = 1;
static mut HP: usize = 0;
static mut SCROLL: i32 = 0;
static mut BOTTOM: i32 = 0;
static mut LID: u8 = 0;
static mut FOC: usize = 0;

#[derive(Clone, Copy)]
struct Lk {
    id: u8,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

pub fn addr() -> &'static str {
    unsafe { ADDRS[CUR] }
}

fn tag_name(t: &str) -> &str {
    if t.starts_with('/') {
        let n = t.find(' ').unwrap_or(t.len());
        return &t[..n];
    }
    let n = t.find(|c: char| c == ' ' || c == '/').unwrap_or(t.len());
    &t[..n]
}

fn attr<'a>(t: &'a str, k: &str) -> &'a str {
    let tb = t.as_bytes();
    let kb = k.as_bytes();
    let mut i = 0;
    while i + kb.len() < tb.len() {
        if &tb[i..i + kb.len()] == kb {
            let mut j = i + kb.len();
            if j < tb.len() && tb[j] == b'=' {
                j += 1;
            }
            if j < tb.len() && tb[j] == b'"' {
                j += 1;
                let s = j;
                while j < tb.len() && tb[j] != b'"' {
                    j += 1;
                }
                return &t[s..j.min(t.len())];
            }
        }
        i += 1;
    }
    ""
}

fn link_id(h: &str) -> u8 {
    match h {
        "start" => 0,
        "engines" => 1,
        "compat" => 2,
        "status" => 3,
        "live" => 4,
        "run" => 5,
        _ => 6,
    }
}

fn next_focus(cur: usize, n: usize) -> usize {
    if n == 0 { 0 } else { (cur + 1) % n }
}

fn nav_to(id: usize) {
    unsafe {
        if HP + 1 < 12 {
            HIST[HP] = CUR as u8;
            HP += 1;
            HIST[HP] = id as u8;
        } else {
            let mut i = 1usize;
            while i < 12 {
                HIST[i - 1] = HIST[i];
                i += 1;
            }
            HP = 11;
            HIST[11] = id as u8;
        }
        HN = HP + 1;
        CUR = id;
        SCROLL = 0;
        FOC = 0;
        if id == 4 {
            fetch_live();
        }
    }
}

fn put_str(dst: &mut [u8; 3072], pos: &mut usize, s: &str) {
    let b = s.as_bytes();
    let n = b.len().min(dst.len().saturating_sub(*pos));
    dst[*pos..*pos + n].copy_from_slice(&b[..n]);
    *pos += n;
}

fn put_escaped(dst: &mut [u8; 3072], pos: &mut usize, b: &[u8]) {
    let mut i = 0usize;
    while i < b.len() {
        let c = b[i];
        let add: &[u8] = match c {
            b'<' => b"[",
            b'>' => b"]",
            b'&' => b"+",
            _ => &b[i..i + 1],
        };
        let n = add.len().min(dst.len().saturating_sub(*pos));
        dst[*pos..*pos + n].copy_from_slice(&add[..n]);
        *pos += n;
        i += 1;
    }
}

fn fetch_live() {
    let mut raw = [0u8; 1024];
    let n = crate::cloud::fetch_at("pay.mcwfcc.win", 443, "/wfos/live.txt", &mut raw);
    crate::desktop::slog("[wfo] live fetch=");
    crate::desktop::slogu(n as u64);
    crate::desktop::slog("\n");
    unsafe {
        LIVE_N = n;
        LIVE_PLEN = 0;
        put_str(&mut *(&raw mut LIVE_PAGE), &mut *(&raw mut LIVE_PLEN), "<h1>在线拉取 · wfo://live</h1>");
        if n == 0 {
            LIVE_STATE = 2;
            put_str(&mut *(&raw mut LIVE_PAGE), &mut *(&raw mut LIVE_PLEN), "<row a=\"状态\" b=\"拉取失败：无法连接远端或网络未就绪\"/><p>来源：pay.mcwfcc.win/wfos/live.txt（HTTPS 443）。请确认联网后重试。</p>");
        } else {
            LIVE_STATE = 1;
            put_str(&mut *(&raw mut LIVE_PAGE), &mut *(&raw mut LIVE_PLEN), "<row a=\"来源\" b=\"pay.mcwfcc.win/wfos/live.txt\"/><row a=\"传输\" b=\"HTTPS + 内置 TLS 客户端\"/><row a=\"长度\" b=\"已接收文本\"/>");
            let mut start = 0usize;
            let mut i = 0usize;
            while i <= n {
                if i == n || raw[i] == b'\n' {
                    if i > start {
                        put_str(&mut *(&raw mut LIVE_PAGE), &mut *(&raw mut LIVE_PLEN), "<p>");
                        let mut j = start;
                        while j < i && raw[j] == b'\r' { j += 1; }
                        put_escaped(&mut *(&raw mut LIVE_PAGE), &mut *(&raw mut LIVE_PLEN), &raw[j..i]);
                        put_str(&mut *(&raw mut LIVE_PAGE), &mut *(&raw mut LIVE_PLEN), "</p>");
                    }
                    start = i + 1;
                }
                i += 1;
            }
        }
        put_str(&mut *(&raw mut LIVE_PAGE), &mut *(&raw mut LIVE_PLEN), "<a href=\"live\">→ 重新拉取</a><a href=\"start\">→ 返回首页</a>");
        LIVE_STATE |= 0x80;
    }
}

static mut EXL: usize = 0;
static mut EXS: [u8; 32] = [0; 32];
static mut EXI: bool = false;

fn scan_exe() {
    unsafe {
        if EXI {
            return;
        }
        EXI = true;
        let w = crate::wfs::Wfs::new(crate::main_ramdisk());
        if !w.valid() {
            return;
        }
        w.list(|_ino, nm| {
            if nm.len() < 5 || nm.len() > 31 {
                return;
            }
            if !nm.ends_with(b".exe") && !nm.ends_with(b".EXE") {
                return;
            }
            if EXL != 0 {
                return;
            }
            EXL = nm.len();
            EXS[..EXL].copy_from_slice(nm);
        });
    }
}

fn exe_name() -> &'static str {
    unsafe {
        if EXL == 0 {
            return "";
        }
        core::str::from_utf8(&EXS[..EXL]).unwrap_or("")
    }
}

pub fn launch() -> bool {
    scan_exe();
    let n = exe_name();
    if n.is_empty() {
        return false;
    }
    if n.ends_with(".exe") || n.ends_with(".EXE") {
        crate::set_compat(n);
        crate::run("pehost.wfx");
    } else {
        crate::run(n);
    }
    true
}

struct Ctx<'a> {
    g: &'a Screen,
    x: i32,
    w: i32,
    cx: i32,
    cy: i32,
    lh: i32,
    color: u32,
    bold: bool,
    lx: i32,
    ly: i32,
    ytop: i32,
    ybot: i32,
}

impl<'a> Ctx<'a> {
    fn put(&mut self, ch: u32) {
        if ch == b'\n' as u32 || ch == b'\r' as u32 {
            return;
        }
        let adv = font::advance(ch);
        if adv > 0 && self.cx + adv > self.x + self.w {
            self.cx = self.x;
            self.cy += self.lh;
        }
        if self.cy >= self.ytop && self.cy + 14 <= self.ybot {
            let mut b = [0u8; 4];
            let s = char::from_u32(ch).unwrap_or('?').encode_utf8(&mut b);
            self.g.text(self.cx, self.cy, s, self.color);
            if self.bold {
                self.g.text(self.cx + 1, self.cy, s, self.color);
            }
        }
        self.cx += adv;
    }

    fn text(&mut self, s: &str) {
        for ch in s.chars() {
            self.put(ch as u32);
        }
    }

    fn nl(&mut self) {
        self.cx = self.x;
        self.cy += self.lh;
    }

    fn gap(&mut self, h: i32) {
        self.nl();
        self.cy += h;
    }

    fn head(&mut self) {
        self.gap(6);
        if self.cy >= self.ytop && self.cy + 18 <= self.ybot {
            self.g.rect(self.x, self.cy + 2, 3, 14, BAR);
        }
        self.cx = self.x + 12;
    }

    fn card(&mut self, a: &str, b: &str) {
        self.nl();
        self.cy += 2;
        let pad = 5i32;
        let lh = 16i32;
        let maxw = (self.w - 20).max(40);
        // 先计算 b 在整行宽度下需要几行（不再在中点硬截断）
        let mut lines = 1i32;
        let mut lw = 0i32;
        for ch in b.chars() {
            let adv = font::advance(ch as u32);
            if lw > 0 && lw + adv > maxw {
                lines += 1;
                lw = 0;
            }
            lw += adv;
        }
        let h = pad + 14 + lines * lh + pad - 2;
        if self.cy >= self.ytop - h && self.cy + h <= self.ybot {
            self.g.round(self.x, self.cy, self.w, h, 6, CARD);
            self.g.text(self.x + 10, self.cy + pad, a, INK);
            let mut by = self.cy + pad + 17;
            let mut start = 0usize;
            let mut xw = 0i32;
            for (i, ch) in b.char_indices() {
                let adv = font::advance(ch as u32);
                if xw > 0 && xw + adv > maxw {
                    self.g.text(self.x + 10, by, &b[start..i], SUB);
                    by += lh;
                    start = i;
                    xw = 0;
                }
                xw += adv;
            }
            if start < b.len() {
                self.g.text(self.x + 10, by, &b[start..], SUB);
            }
        }
        self.cy += h + 3;
        self.cx = self.x;
    }
}

fn render(g: &Screen, page: &str, x: i32, y: i32, w: i32, ymax: i32) {
    unsafe {
        LN = 0;
    }
    let sc = unsafe { SCROLL };
    let mut c = Ctx {
        g,
        x,
        w,
        cx: x,
        cy: y - sc,
        lh: 20,
        color: INK,
        bold: false,
        lx: 0,
        ly: 0,
        ytop: y,
        ybot: ymax,
    };
    let bytes = page.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'>' {
                j += 1;
            }
            let raw = core::str::from_utf8(&bytes[i + 1..j.min(bytes.len())]).unwrap_or("");
            let name = tag_name(raw);
            match name {
                "h1" => {
                    c.head();
                    c.color = INK;
                    c.bold = true;
                }
                "h2" => {
                    c.head();
                    c.color = SUB;
                    c.bold = true;
                }
                "/h1" | "/h2" => {
                    c.bold = false;
                    c.color = INK;
                    c.nl();
                }
                "p" => c.nl(),
                "row" => c.card(attr(raw, "a"), attr(raw, "b")),
                "exe" => {
                    scan_exe();
                    let n = exe_name();
                    c.nl();
                    c.text("  ");
                    if n.is_empty() {
                        c.color = SUB;
                        c.text("卷内暂未发现 PE 程序");
                    } else {
                        c.bold = true;
                        c.text(n);
                        c.bold = false;
                    }
                    c.color = INK;
                    c.nl();
                }
                "a" => {
                    unsafe {
                        LID = link_id(attr(raw, "href"));
                    }
                    c.nl();
                    if unsafe { LN } == unsafe { FOC } && c.cy >= c.ytop && c.cy + 18 <= c.ybot {
                        c.g.round(c.x, c.cy - 2, c.w, 20, 4, 0x00E6_F0FE);
                    }
                    c.color = LINK;
                    c.cx = c.x + 8;
                    c.lx = c.x + 8;
                    c.ly = c.cy;
                }
                "/a" => {
                    unsafe {
                        let n = LN;
                        if n < 16 {
                            LKS[n] = Lk { id: LID, x: c.lx, y: c.ly, w: (c.cx - c.lx).max(40), h: 20 };
                            LN = n + 1;
                        }
                    }
                    c.color = INK;
                    c.nl();
                }
                "hr" => {
                    c.nl();
                    if c.cy >= c.ytop && c.cy + 8 <= c.ybot {
                        c.g.hline(c.x, c.cy + 4, c.w, 0x00E3_E8EF);
                    }
                    c.cy += 10;
                }
                _ => {}
            }
            i = j + 1;
            continue;
        }
        let ch = font::next_char(bytes, &mut i);
        c.put(ch);
    }
    unsafe {
        BOTTOM = c.cy + 8;
    }
}

pub fn page(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.rect(x, y, w, h, 0x00FF_FFFF);
    let ymax = y + h;
    let cur = unsafe { CUR };
    let pg = if cur == 4 {
        unsafe {
            if LIVE_STATE & 0x80 != 0 {
                core::str::from_utf8(&LIVE_PAGE[..LIVE_PLEN]).unwrap_or(P4)
            } else {
                P4
            }
        }
    } else {
        unsafe { PAGES[cur] }
    };
    render(g, pg, x + 16, y + 10, w - 36, ymax - 6);
    unsafe {
        let maxs = (BOTTOM - ymax + 12).max(0);
        if SCROLL > maxs {
            SCROLL = maxs;
        }
        if SCROLL < 0 {
            SCROLL = 0;
        }
    }
    let sc = unsafe { SCROLL };
    let bot = unsafe { BOTTOM };
    if bot > ymax - 12 {
        let total = (bot - y + 24).max(h);
        let th = (h * h / total).max(24).min(h);
        let maxs = (bot - ymax + 12).max(1);
        let ty = y + (h - th) * sc / maxs;
        g.round(x + w - 8, ty, 3, th, 1, 0x00C3_CCD8);
    }
}

pub fn click(mx: i32, my: i32, x: i32, y: i32, _w: i32, h: i32) -> bool {
    if my >= y + 76 && my <= y + 108 {
        if mx >= x + 22 && mx < x + 46 {
            unsafe {
                if HP > 0 {
                    HP -= 1;
                    CUR = HIST[HP] as usize;
                    SCROLL = 0;
                    FOC = 0;
                }
            }
            return true;
        }
        if mx >= x + 50 && mx < x + 74 {
            unsafe {
                if HP + 1 < HN {
                    HP += 1;
                    CUR = HIST[HP] as usize;
                    SCROLL = 0;
                    FOC = 0;
                }
            }
            return true;
        }
        if mx >= x + 78 && mx < x + 102 {
            unsafe {
                SCROLL = 0;
                if CUR == 4 {
                    fetch_live();
                }
            }
            return true;
        }
        return false;
    }
    let mut hit_id = 255u8;
    unsafe {
        let mut i = 0;
        while i < LN {
            let l = LKS[i];
            if mx >= l.x && mx <= l.x + l.w && my >= l.y && my <= l.y + l.h {
                hit_id = l.id;
            }
            i += 1;
        }
    }
    if hit_id != 255 {
        if hit_id == 5 {
            launch();
            return true;
        }
        if hit_id == 6 {
            return true;
        }
        nav_to(hit_id as usize);
        return true;
    }
    let top = y + 120;
    if my > top && my < y + h {
        unsafe {
            if my < top + (h - 132) / 2 {
                SCROLL = (SCROLL - 84).max(0);
            } else {
                SCROLL += 84;
            }
        }
        return true;
    }
    false
}

fn activate(id: u8) -> bool {
    if id == 5 {
        launch();
        return true;
    }
    if id > 4 {
        return true;
    }
    nav_to(id as usize);
    true
}

pub fn key(k: u8) -> bool {
    match k {
        1 => {
            unsafe { FOC = next_focus(FOC, LN) };
            true
        }
        2 => {
            let mut id = 255u8;
            unsafe {
                if LN > 0 && FOC >= LN {
                    FOC = 0;
                }
                if FOC < LN {
                    id = LKS[FOC].id;
                }
            }
            if id == 255 {
                return false;
            }
            activate(id)
        }
        3 => {
            unsafe { SCROLL = (SCROLL - 84).max(0) };
            true
        }
        4 => {
            unsafe { SCROLL += 84 };
            true
        }
        5 => {
            unsafe { SCROLL = (SCROLL - 168).max(0) };
            true
        }
        6 => {
            unsafe { SCROLL += 168 };
            true
        }
        7 => {
            unsafe {
                SCROLL = 0;
                if CUR == 4 {
                    fetch_live();
                }
            }
            true
        }
        _ => false,
    }
}

pub fn scroll(d: i32) {
    unsafe {
        SCROLL = (SCROLL + d).max(0);
    }
}

pub fn selftest() -> (usize, usize) {
    let mut pass = 0;
    let mut fail = 0;
    let mut bad = 0;
    if attr("<row a=\"文档流\" b=\"换行\"/>", "a") == "文档流" {
        pass += 1;
    } else {
        fail += 1;
    }
    if attr("<row a=\"x\"/>", "b").is_empty() {
        pass += 1;
    } else {
        bad += 1;
    }
    if attr("p", "href").is_empty() && attr("<a href=\"\">", "href").is_empty() {
        pass += 1;
    } else {
        bad += 1;
    }
    if tag_name("a href=\"x\"") == "a" && tag_name("h1") == "h1" && tag_name("") == "" && tag_name("exe/") == "exe" && tag_name("/h1") == "/h1" {
        pass += 1;
    } else {
        bad += 1;
    }
    if link_id("engines") == 1 && link_id("status") == 3 && link_id("live") == 4 && link_id("run") == 5 && link_id("../etc/passwd") == 6 && link_id("") == 6 {
        pass += 1;
    } else {
        bad += 1;
    }
    let mut i = 0;
    let mut ok = true;
    while i < PAGES.len() {
        if !PAGES[i].starts_with("<h1>") || PAGES[i].len() > 1400 {
            ok = false;
        }
        i += 1;
    }
    if ok {
        pass += 1;
    } else {
        bad += 1;
    }
    if next_focus(0, 0) == 0 && next_focus(7, 12) == 8 && next_focus(11, 12) == 0 && next_focus(0, 3) == 1 {
        pass += 1;
    } else {
        bad += 1;
    }
    let badin: &'static str = "<a href=>p<h1<row a= b=\"/><img src=<script>";
    let bb = badin.as_bytes();
    let mut j = 0usize;
    while j < bb.len() {
        if bb[j] == b'<' {
            let mut k = j + 1;
            while k < bb.len() && bb[k] != b'>' {
                k += 1;
            }
            if k >= bb.len() {
                j = bb.len();
                break;
            }
            j = k;
        }
        j += 1;
    }
    if j >= bb.len() {
        pass += 1;
    } else {
        bad += 1;
    }
    if unsafe { ADDRS[CUR] }.starts_with("wfo://") {
        pass += 1;
    } else {
        bad += 1;
    }
    if link_id("live") == 4 && ADDRS.len() == 5 && ADDRS[4] == "wfo://live" && P4.contains("live") {
        pass += 1;
    } else {
        bad += 1;
    }
    fail += bad;
    (pass, fail)
}
