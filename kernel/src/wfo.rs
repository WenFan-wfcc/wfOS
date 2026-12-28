// wfOS x64 · WFO 浏览器内核（独立 HTML 子集解析与排版，无第三方引擎）
// 版权所有 (c) 2026 WenFan_wfcc，保留一切权利。
use crate::desktop::{Screen, ACC, DIM, FG};
use crate::font;

const WIN: u32 = 0x001B_2433;
const BAR: u32 = 0x0022_3547;
const RED: u32 = 0x00C0_4A44;
const LINE: u32 = 0x0033_4A60;

const PAGE: &str = "<h1>WFO 引擎</h1><p>WFO 是 wfOS 自研的浏览器内核：自己解析标签、自己排版、自己绘制，不依赖任何现成引擎。</p><h2>已经支持</h2><p>· 标题与段落自动换行</p><p>· 超链接样式与分隔线</p><p>· 图片占位与自适应宽度</p><p>· 窗口自适应缩放，720p 到 4K 都清晰</p><hr><p>地址栏输入 wfo://start 即可回到本页；接入网络后可以直接打开真实网页。</p><a>wfo://start</a>";

struct Ctx<'a> {
    g: &'a Screen,
    x: i32,
    y: i32,
    w: i32,
    cx: i32,
    cy: i32,
    lh: i32,
    color: u32,
    bullet: bool,
    ymax: i32,
}

impl<'a> Ctx<'a> {
    fn new(g: &'a Screen, x: i32, y: i32, w: i32, ymax: i32) -> Self {
        Ctx { g, x, y, w, cx: x, cy: y, lh: 20, color: FG, bullet: false, ymax }
    }

    fn wrap(&mut self) {
        self.cx = self.x + if self.bullet { 14 } else { 0 };
        self.cy += self.lh;
    }

    fn put(&mut self, ch: u32) {
        if self.cy + 16 > self.ymax {
            return;
        }
        let adv = font::advance(ch);
        if self.cx + adv > self.x + self.w {
            self.wrap();
        }
        let mut b = [0u8; 4];
        let s = char::from_u32(ch).unwrap_or('?').encode_utf8(&mut b);
        self.g.text(self.cx, self.cy, s, self.color);
        self.cx += adv;
    }

    fn line_break(&mut self) {
        self.cx = self.x;
        self.cy += self.lh;
    }

    fn bullet(&mut self) {
        self.g.rect(self.x + 4, self.cy + 6, 4, 4, ACC);
        self.cx = self.x + 14;
        self.bullet = true;
    }

    fn rule(&mut self) {
        self.cy += 6;
        self.g.rect(self.x, self.cy, self.w, 1, LINE);
        self.cy += 8;
        self.cx = self.x;
    }

    fn img(&mut self) {
        if self.cy + 60 > self.y + 120 {
            return;
        }
        self.g.rect(self.x, self.cy, self.w, 52, 0x0011_2233);
        self.g.frame(self.x, self.cy, self.w, 52, LINE);
        self.g.text(self.x + 8, self.cy + 18, "[ 图片 ]", DIM);
        self.cy += 60;
        self.cx = self.x;
    }
}

pub fn window(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    g.rect(x + 4, y + 4, w, h, 0x0007_0E18);
    g.rect(x, y, w, h, WIN);
    g.frame(x, y, w, h, LINE);
    g.rect(x + 1, y + 1, w - 2, 24, BAR);
    g.text(x + 10, y + 5, "WFO 浏览器", FG);
    g.rect(x + w - 22, y + 4, 14, 14, RED);
    g.text(x + w - 19, y + 3, "x", FG);
    g.rect(x + 10, y + 30, w - 20, 20, 0x0011_1C29);
    g.frame(x + 10, y + 30, w - 20, 20, LINE);
    g.text(x + 16, y + 32, "wfo://start", ACC);
    g.text(x + w - 66, y + 32, "64.0", DIM);
    g.rect(x + 10, y + 54, w - 20, h - 66, 0x0013_1B26);
    render(g, x + 20, y + 62, w - 40, y + h - 16);
}

fn render(g: &Screen, x: i32, y: i32, w: i32, ymax: i32) {
    let mut c = Ctx::new(g, x, y, w, ymax);
    let bytes = PAGE.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'>' {
                j += 1;
            }
            let tag = core::str::from_utf8(&bytes[i + 1..j]).unwrap_or("");
            match tag {
                "h1" => {
                    c.line_break();
                    c.color = ACC;
                    c.lh = 26;
                }
                "/h1" => {
                    c.line_break();
                    c.color = FG;
                    c.lh = 20;
                }
                "h2" => {
                    c.line_break();
                    c.color = 0x00D8_B060;
                    c.lh = 22;
                }
                "/h2" => {
                    c.line_break();
                    c.color = FG;
                    c.lh = 20;
                }
                "p" => c.line_break(),
                "/p" => c.line_break(),
                "ul" => c.line_break(),
                "li" => {
                    c.line_break();
                    c.bullet();
                }
                "a" => {
                    c.line_break();
                    c.color = ACC;
                }
                "/a" => {
                    c.line_break();
                    c.color = FG;
                    c.g.rect(c.x, c.cy - 3, c.w / 3, 1, ACC);
                }
                "hr" => c.rule(),
                "img" => c.img(),
                _ => {}
            }
            i = j + 1;
            continue;
        }
        let ch = font::next_char(bytes, &mut i);
        if ch == b'\n' as u32 || ch == b'\r' as u32 {
            continue;
        }
        c.put(ch);
    }
}
