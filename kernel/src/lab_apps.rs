// wfOS · 实验性应用源码（暂不在系统内启用）· WenFan_wfcc
//
// 本文件未在 main.rs 声明 mod，因此不参与构建、不进 ISO，仅作源码保留。
// 启用方法：在 main.rs 加 `mod lab_apps;`，恢复 desktop.rs 里的 KIND_NAMES /
// SP_KINDS / winsize / win_draw / glyph / 点击分支与拖动笔迹调用，
// 并把 desktop.rs 中的 seg/num/hit/text_width 等辅助函数与 Screen、St 改为 pub(crate)。
//
// 希沃白板：点阵画布 + 笔 / 橡皮 / 清空 / 保存。
// 视频展台：预览区 + 拍照 / 冻结 / 放大 / 缩小 / 旋转。

static mut WBP: [i32; 4096] = [0; 4096];
static mut WBN: usize = 0;
static mut WBTOOL: u8 = 0;
static mut WBCOL: u8 = 0;

fn wb_push(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    let st = unsafe { &*(&raw const ST) };
    let cx0 = x + 66;
    let cy0 = y + 48;
    let cw = w - 78;
    let ch = h - 96;
    if st.mx < cx0 || st.my < cy0 || st.mx >= cx0 + cw || st.my >= cy0 + ch {
        return;
    }
    unsafe {
        if WBTOOL == 1 {
            let n = WBN;
            let mut i = 0;
            while i + 1 < n {
                let dx = WBP[i] - st.mx;
                let dy = WBP[i + 1] - st.my;
                if dx * dx + dy * dy < 400 {
                    WBP[i] = -9999;
                }
                i += 2;
            }
            return;
        }
        if WBN + 2 > 4096 {
            WBN = 0;
        }
        let n = WBN;
        WBP[n] = st.mx;
        WBP[n + 1] = st.my;
        WBN = n + 2;
    }
    let _ = g;
}

fn whiteboard(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    let st = unsafe { &*(&raw const ST) };
    g.round(x + 8, y + 44, 58, h - 60, 10, 0x00F5F8FC);
    let tools = ["笔", "橡皮", "清空", "保存"];
    let cols = [ACC, 0x00F2A33C, 0x00E05A5A, GREEN];
    let mut i = 0;
    while i < 4 {
        let ty = y + 52 + i as i32 * 62;
        let tb = unsafe { WBTOOL } as i32;
        let on = i < 2 && tb == i as i32;
        g.round(x + 12, ty, 50, 46, 8, if on { 0x00E3EEFB } else { 0x00FBFCFE });
        if on {
            g.frame(x + 12, ty, 50, 46, ACC);
        }
        let ic = cols[i];
        match i {
            0 => {
                seg(g, x + 26, ty + 32, x + 38, ty + 12, ic);
                g.rect(x + 23, ty + 31, 6, 4, ic);
            }
            1 => {
                g.round(x + 24, ty + 14, 26, 18, 4, ic);
                g.rect(x + 24, ty + 20, 26, 6, 0x00FFFFFF);
            }
            _ => {
                g.circle(x + 37, ty + 23, 9, ic);
                g.rect(x + 36, ty + 15, 3, 9, 0x00FFFFFF);
            }
        }
        g.text_center(x + 12, 50, ty + 50, tools[i], DIM);
        i += 1;
    }
    let cx0 = x + 66;
    let cy0 = y + 48;
    let cw = w - 78;
    let ch = h - 96;
    g.round(cx0, cy0, cw, ch, 6, 0x00FFFFFF);
    g.frame(cx0, cy0, cw, ch, LINE);
    let mut gx = cx0 + 16;
    while gx < cx0 + cw - 8 {
        let mut gy = cy0 + 16;
        while gy < cy0 + ch - 8 {
            g.rect(gx, gy, 1, 1, 0x00DCE4EE);
            gy += 24;
        }
        gx += 24;
    }
    unsafe {
        let n = WBN;
        let mut i = 0;
        while i + 3 < n {
            if WBP[i] > -9000 && WBP[i + 2] > -9000 {
                seg(g, WBP[i], WBP[i + 1], WBP[i + 2], WBP[i + 3], ACC);
            }
            i += 2;
        }
    }
    let n = unsafe { WBN } / 2;
    g.text(x + 14, y + h - 42, "画布 1280 × 720 · 笔迹 ", DIM);
    num(g, x + 190, y + h - 42, n as u64, ACC);
}

static mut CAMSHOT: u8 = 0;
static mut CAMZOOM: i32 = 100;

fn camstage(g: &Screen, x: i32, y: i32, w: i32, h: i32) {
    let px = x + 12;
    let py = y + 46;
    let pw = w - 132;
    let ph = h - 88;
    g.round(px, py, pw, ph, 6, 0x00151A22);
    let z = unsafe { CAMZOOM };
    let cxp = px + pw / 2;
    let cyp = py + ph / 2;
    let mut r = ph / 3 * z / 100;
    if r > ph / 2 - 8 {
        r = ph / 2 - 8;
    }
    g.circle(cxp, cyp, r, 0x002A3444);
    g.circle(cxp, cyp, r / 2, 0x003B4A60);
    g.text_center(px, pw, py + ph - 26, "视频展台 · 摄像头画面（预览）", 0x0090A4BC);
    let tx = x + w - 112;
    g.round(tx, py, 100, ph, 10, 0x00F5F8FC);
    let ops = ["拍照", "冻结", "放大", "缩小", "旋转"];
    let mut i = 0;
    while i < 5 {
        let by = py + 10 + i as i32 * 46;
        let on = i == 1 && unsafe { CAMSHOT } == 1;
        g.round(tx + 10, by, 80, 36, 8, if on { 0x00E3EEFB } else { 0x00FBFCFE });
        g.frame(tx + 10, by, 80, 36, if on { ACC } else { LINE });
        g.text_center(tx + 10, 80, by + 12, ops[i], if on { ACC } else { FG });
        i += 1;
    }
    let mut t = [0u8; 32];
    let mut n = 0;
    for ch in "缩放 ".as_bytes() {
        t[n] = *ch;
        n += 1;
    }
    let mut m = n;
    if z >= 100 {
        t[m] = b'1';
        m += 1;
        t[m] = b'0';
        m += 1;
        t[m] = b'0';
        m += 1;
    } else {
        t[m] = b'0' + (z / 10) as u8;
        m += 1;
    }
    t[m] = b'%';
    g.text(x + 14, y + h - 30, core::str::from_utf8(&t[..m + 1]).unwrap_or(""), DIM);
}

