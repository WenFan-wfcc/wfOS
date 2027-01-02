#!/usr/bin/env python3
"""wfOS 图形输入实测驱动（QEMU QMP + gdbstub 绝对邮箱）。

依赖：QEMU 启动加 -qmp tcp:127.0.0.1:4470 -gdb tcp::1235 -vnc 127.0.0.1:1
用法：
  python3 tools/input_matrix.py --env qemu-seabios baseline
  python3 tools/input_matrix.py --env qemu-seabios interact
  python3 tools/input_matrix.py --env qemu-seabios keyboard
  python3 tools/input_matrix.py --env qemu-seabios ps2
"""
import argparse
import json
import math
import os
import sys
import time
from PIL import Image, ImageChops

sys.path.insert(0, os.path.dirname(__file__))
from wfos_auto import QMP
from input_probe import cursor_detect, diff_regions, load, save_opt

EV = 'docs/evidence-input'

# 与 kernel/src/mouse.rs 相同的 Apple 默认加速度表（Q16.16，已按 400dpi/67Hz 与 96/67 归一化）。
# PS/2 相对注入默认按 1.0× 验证；绝对邮箱不经过此曲线。
ACCEL_POINTS = [
    (0, 0), (173056, 35213), (1685426, 1549388), (4695116, 8920721),
    (8968877, 13052423), (11436823, 13944495), (13483408, 14085349),
    (14235832, 14085349), (14867868, 14085349), (15650388, 14085349),
]


def accel_step(dx, dy, ax=0, ay=0, speed_q16=65536):
    """返回 (整数增量x, 整数增量y, 新余数x, 新余数y)，与内核 mouse::accel 一致。"""
    v = max(1, math.isqrt(dx * dx + dy * dy))
    vq = v << 16
    if vq >= ACCEL_POINTS[-1][0]:
        yq = ACCEL_POINTS[-1][1]
    else:
        i = 1
        while i < len(ACCEL_POINTS) - 1 and vq > ACCEL_POINTS[i][0]:
            i += 1
        x0, y0 = ACCEL_POINTS[i - 1]
        x1, y1 = ACCEL_POINTS[i]
        yq = y0 + (y1 - y0) * (vq - x0) // (x1 - x0)
    gain = ((yq << 16) // vq) * speed_q16 >> 16
    ox = dx * gain + ax
    oy = dy * gain + ay
    ix = ox >> 16
    iy = oy >> 16
    return ix, iy, ox - (ix << 16), oy - (iy << 16)


class Driver:
    def __init__(self, env, qmp=4470, gdb=1235):
        self.env = env
        self.q = QMP('127.0.0.1', qmp)
        self.gdb_port = gdb
        self.results = []
        self.scale = 2
        self.w = 2560
        self.h = 1600

    def geom(self):
        s = self.scale
        uw, uh = self.w // s, self.h // s
        ty = uh - 46
        sx = max(8, (uw - 428) // 2)
        return {'uw': uw, 'uh': uh, 'ty': ty,
                'start': (sx + 54, ty + 23),
                'tb': [(sx + 116 + i * 52 + 22, ty + 23) for i in range(6)],
                'icon0': (56, 56),
                'center': (uw // 2, uh // 2),
                'bottomright': (uw - 20, uh - 60)}

    def abs_inject(self, x, y, btn):
        sys.path.insert(0, os.path.dirname(__file__))
        import qemu_abs
        g = qemu_abs.GDB('127.0.0.1', self.gdb_port)
        g.inject(x, y, btn)
        g.close()

    def move(self, x, y, delay=0.28):
        self.abs_inject(int(x), int(y), 0)
        time.sleep(delay)

    def press(self, x, y, delay=0.45):
        self.abs_inject(int(x), int(y), 1)
        time.sleep(0.10)
        self.abs_inject(int(x), int(y), 0)
        time.sleep(delay)

    def drag(self, x0, y0, x1, y1, steps=10, delay=0.15):
        self.abs_inject(int(x0), int(y0), 0)
        time.sleep(0.12)
        self.abs_inject(int(x0), int(y0), 1)
        time.sleep(0.12)
        for i in range(1, steps + 1):
            x = x0 + (x1 - x0) * i // steps
            y = y0 + (y1 - y0) * i // steps
            self.abs_inject(x, y, 1)
            time.sleep(delay)
        self.abs_inject(int(x1), int(y1), 0)
        time.sleep(0.30)

    def raw(self, cmd, args=None):
        return self.q.cmd(cmd, args or {})

    def shot(self, name, stable=True, retries=8):
        path = os.path.join(EV, name)
        prev_cur = None
        img = None
        for i in range(retries):
            self.raw('screendump', {'filename': '/tmp/opencode/_cap.png'})
            img = load('/tmp/opencode/_cap.png')
            self.w, self.h = img.size
            self.scale = max(1, self.w // 1280)
            cur = cursor_detect(img, self.scale)
            if not stable or (cur and prev_cur and cur[:2] == prev_cur[:2]):
                break
            prev_cur = cur[:2] if cur else None
            time.sleep(0.3)
        sz = save_opt(img, path)
        r = cursor_detect(img, self.scale)
        print('SHOT %s bytes=%d cursor=%s' % (name, sz, r))
        return img, r

    def check_pos(self, name, tx, ty, img=None, cur=None, note=''):
        if img is None or cur is None:
            img, cur = self.shot(name)
        else:
            save_opt(img, os.path.join(EV, name))
            print('SHOT %s cursor=%s' % (name, cur))
        err = None
        if cur:
            err = ((cur[0] - tx) ** 2 + (cur[1] - ty) ** 2) ** 0.5
        rec = {'frame': name, 'target': [tx, ty], 'cursor': cur[:2] if cur else None,
               'error_px': err, 'note': note, 'black_px': cur[3] if cur else 0}
        self.results.append(rec)
        return rec

    def key(self, name):
        KEYS = {'enter': 'ret', 'esc': 'esc', 'space': 'spc', 'tab': 'tab',
                'up': 'up', 'down': 'down', 'left': 'left', 'right': 'right',
                'alt': 'alt', 'ctrl': 'ctrl', 'win': 'win'}
        self.raw('send-key', {'keys': [{'type': 'qcode', 'data': KEYS.get(name, name)}]})
        time.sleep(0.20)

    def combo(self, *names):
        keys = [{'type': 'qcode', 'data': {'alt': 'alt', 'ctrl': 'ctrl', 'win': 'meta_l',
                                           'win_l': 'meta_l', 'shift': 'shift'}.get(n, n)} for n in names]
        self.raw('send-key', {'keys': keys})
        time.sleep(0.35)

    def type_text(self, text):
        KM = {'-': 'minus', '.': 'dot', '/': 'slash', '@': 'shift-2', '_': 'shift-minus', ':': 'shift-semicolon'}
        for ch in text:
            if ch.isalpha():
                k = ('shift-' if ch.isupper() else '') + ch.lower()
            elif ch.isdigit():
                k = ch
            elif ch == ' ':
                k = 'spc'
            elif ch in KM:
                k = KM[ch]
            else:
                continue
            self.raw('send-key', {'keys': [{'type': 'qcode', 'data': k}]})
            time.sleep(0.06)

    def dump(self, file):
        with open(file, 'w') as f:
            json.dump({'env': self.env, 'results': self.results}, f, ensure_ascii=False, indent=2)
        print('WROTE', file)


def baseline(d):
    g = d.geom()
    pts = [('start', None), ('100x100', (100, 100)), ('center', g['center']),
           ('bottomright', g['bottomright'])]
    prev = None
    for tag, xy in pts:
        if xy:
            d.move(*xy, delay=0.45)
        img, cur = d.shot('%s-mouse-%s.png' % (d.env, tag))
        err = None
        if xy and cur:
            err = ((cur[0] - xy[0]) ** 2 + (cur[1] - xy[1]) ** 2) ** 0.5
        ghost = None
        if prev and cur:
            ox, oy = prev[0], prev[1]
            # 旧光标 16x23 逻辑块内不得再出现纯黑描边
            px = img.load()
            s = d.scale
            old_black = sum(1 for y in range((oy - 1) * s, (oy + 22) * s)
                            for x in range((ox - 1) * s, (ox + 16) * s)
                            if 0 <= x < d.w and 0 <= y < d.h and px[x, y] == (0, 0, 0))
            ghost = old_black
        rec = {'frame': '%s-mouse-%s.png' % (d.env, tag), 'target': list(xy) if xy else None,
               'cursor': cur[:2] if cur else None, 'error_px': err,
               'black_px': cur[3] if cur else 0, 'old_cursor_black_px': ghost}
        d.results.append(rec)
        print('BASE', json.dumps(rec))
        prev = cur[:2] if cur else None
    # 连续快速移动
    cx, cy = g['center']
    uw, uh = g['uw'], g['uh']
    path = [(120, 120), (uw - 180, 120), (uw - 180, uh - 100), (120, uh - 100),
            (cx, cy), (300, 250), (uw - 380, uh - 200), (cx, cy)]
    for x, y in path:
        d.abs_inject(x, y, 0)
        time.sleep(0.12)
    time.sleep(0.8)
    d.check_pos('%s-mouse-rapid.png' % d.env, cx, cy, note='8 步连续快速移动后的终点')
    d.dump('/root/results_%s_baseline.json' % d.env)


def color_count(img, box, rgb, step=4):
    px = img.load()
    n = 0
    for y in range(box[1], box[3], step):
        for x in range(box[0], box[2], step):
            if 0 <= x < img.size[0] and 0 <= y < img.size[1] and px[x, y] == rgb:
                n += 1
    return n


def color_bbox(img, rgb, region=None, step=2):
    px = img.load()
    w, h = img.size
    x0, y0, x1, y1 = region if region else (0, 0, w, h)
    xs, ys = [], []
    for y in range(y0, min(y1, h), step):
        for x in range(x0, min(x1, w), step):
            if px[x, y] == rgb:
                xs.append(x); ys.append(y)
    return (min(xs), min(ys), max(xs), max(ys)) if xs else None


def interact(d):
    g = d.geom()
    sx, sy = g['start']
    panel = ((g['uw'] - 600) // 2 * d.scale, (g['ty'] - 510) * d.scale,
             (g['uw'] + 600) // 2 * d.scale, (g['ty'] - 10) * d.scale)
    cell = (8 * d.scale, 8 * d.scale, 104 * d.scale, 104 * d.scale)
    d.move(sx, sy)
    pre, _ = d.shot('%s-click-start-before.png' % d.env)
    if color_count(pre, panel, (255, 255, 255)) > 500:
        d.press(sx, sy)
        time.sleep(0.5)
        b, _ = d.shot('%s-click-start-before.png' % d.env)
    else:
        b = pre
    d.press(sx, sy)
    a, _ = d.shot('%s-click-start-after.png' % d.env)
    rec = {'frame': '%s-click-start-after.png' % d.env, 'action': '点击开始按钮 (%d,%d)' % (sx, sy),
           'panel_white_before': color_count(b, panel, (255, 255, 255)),
           'panel_white_after': color_count(a, panel, (255, 255, 255)),
           'diff_px': diff_regions(b, a)[0]}
    d.results.append(rec); print('INTERACT', json.dumps(rec))
    d.key('esc')
    time.sleep(0.3)
    ix, iy = g['icon0']
    d.move(ix, iy)
    b, _ = d.shot('%s-click-icon-before.png' % d.env)
    d.press(ix, iy)
    a, _ = d.shot('%s-click-icon-after.png' % d.env)
    rec = {'frame': '%s-click-icon-after.png' % d.env, 'action': '点击首格桌面图标 (%d,%d)' % (ix, iy),
           'hover_before': color_count(b, cell, (237, 244, 252)),
           'selected_after': color_count(a, cell, (215, 233, 250)),
           'cursor_visible': cursor_detect(a, d.scale) is not None,
           'diff_px': diff_regions(b, a)[0]}
    d.results.append(rec); print('INTERACT', json.dumps(rec))
    d.dump('/root/results_%s_interact.json' % d.env)


def green_top_run(img, scale=2):
    """检测最前台窗口绿色上边框的长水平段，返回逻辑 (x, y, w)。"""
    w, h = img.size
    mask = ImageChops.difference(img, Image.new('RGB', img.size, (22, 163, 74)))
    mask = mask.convert('L').point(lambda v: 255 if v == 0 else 0)
    box = mask.getbbox()
    if not box:
        return None
    min_len, max_len = 540 * scale, 780 * scale
    best = None
    for y in range(box[1], min(box[3], min(h, 1400 * scale // 2))):
        rb = mask.crop((0, y, w, y + 1)).getbbox()
        if rb and min_len <= rb[2] - rb[0] <= max_len and (best is None or rb[2] - rb[0] > best[2]):
            best = (rb[0], y, rb[2] - rb[0])
    return (best[0] // scale, best[1] // scale, best[2] // scale) if best else None


def wait_window(d, retries=20):
    """等待窗口边框稳定出现（连续两帧一致），避免抓到重绘中间帧。"""
    prev = None
    for _ in range(retries):
        time.sleep(0.3)
        raw_path = '/tmp/opencode/_probe.png'
        d.raw('screendump', {'filename': raw_path})
        win = green_top_run(load(raw_path), d.scale)
        if win and prev == win:
            return win
        prev = win
    return prev


def windows(d):
    g = d.geom()
    tb0, tb1 = g['tb'][0], g['tb'][1]
    d.key('esc')
    time.sleep(0.3)
    win = wait_window(d, 3)
    if not win:
        d.press(*tb0)
        win = wait_window(d, 30)
    b, _ = d.shot('%s-drag-title-before.png' % d.env)
    win = green_top_run(b, d.scale)
    if not win:
        rec = {'frame': '%s-drag-title-before.png' % d.env, 'action': '打开窗口后定位绿色边框', 'status': 'FAIL_NO_WINDOW'}
        d.results.append(rec); print('WINDOW', json.dumps(rec))
        d.dump('/root/results_%s_windows.json' % d.env)
        return
    x0, y0, ww = win
    sx, sy = x0 + ww // 2, y0 + 14
    ex, ey = sx - 200, sy + 100
    d.drag(sx, sy, ex, ey, steps=12)
    a = None
    win2 = None
    for _ in range(10):
        raw_path = '/tmp/opencode/_after.png'
        d.raw('screendump', {'filename': raw_path})
        a = load(raw_path)
        win2 = green_top_run(a, d.scale)
        if win2 and (win2[0] != win[0] or win2[1] != win[1]) and win2[2] == win[2]:
            break
        time.sleep(0.25)
    save_opt(a, os.path.join(EV, '%s-drag-title-after.png' % d.env))
    r = cursor_detect(a, d.scale)
    print('SHOT %s-drag-title-after.png cursor=%s win=%s' % (d.env, r[:2] if r else None, win2))
    rec = {'frame': '%s-drag-title-after.png' % d.env,
           'action': '按住标题栏从 (%d,%d) 拖到 (%d,%d)' % (sx, sy, ex, ey),
           'window_before': win, 'window_after': win2, 'expected_delta': [-200, 100],
           'actual_delta': [win2[0] - win[0], win2[1] - win[1]] if win2 else None}
    d.results.append(rec); print('WINDOW', json.dumps(rec))
    d.press(*tb1)
    time.sleep(1.0)
    sw, _ = d.shot('%s-taskbar-switch-after.png' % d.env)
    rec = {'frame': '%s-taskbar-switch-after.png' % d.env, 'action': '点击任务栏第二个图标 (%d,%d)' % tb1,
           'diff_px': diff_regions(a, sw)[0], 'diff_bbox': diff_regions(a, sw)[1]}
    d.results.append(rec); print('WINDOW', json.dumps(rec))
    d.combo('meta_l', 'x')
    time.sleep(1.2)
    wb2, _ = d.shot('%s-wheel-before.png' % d.env)
    for _ in range(4):
        d.raw('human-monitor-command', {'command-line': 'mouse_button 4'})
        time.sleep(0.15)
    time.sleep(0.8)
    wa2, _ = d.shot('%s-wheel-after.png' % d.env)
    rec = {'frame': '%s-wheel-after.png' % d.env, 'action': 'HMP mouse_button 4 x4（滚轮上）',
           'diff_px': diff_regions(wb2, wa2)[0], 'diff_bbox': diff_regions(wb2, wa2)[1]}
    d.results.append(rec); print('WINDOW', json.dumps(rec))
    d.dump('/root/results_%s_windows.json' % d.env)


def keyboard(d):
    g = d.geom()
    s = d.scale
    panel = ((g['uw'] - 600) // 2 * s, (g['ty'] - 510) * s,
             (g['uw'] + 600) // 2 * s, (g['ty'] - 10) * s)
    steps = []
    prev, _ = d.shot('%s-kbd-start.png' % d.env)
    if color_count(prev, panel, (255, 255, 255)) > 500:
        d.press(*g['start']); time.sleep(0.5)
        prev, _ = d.shot('%s-kbd-start.png' % d.env)
    actions = [
        ('kbd-search-type.png', 'meta_l + 输入 set（开始菜单搜索）',
         lambda: (d.key('meta_l'), time.sleep(0.4), d.type_text('set'), time.sleep(0.4))),
        ('kbd-search-enter.png', '方向键 Down + Enter 启动搜索结果',
         lambda: (d.key('down'), d.key('ret'), time.sleep(0.6))),
        ('kbd-alttab.png', 'Alt+Tab 切换窗口',
         lambda: (d.combo('alt', 'tab'), time.sleep(0.5))),
        ('kbd-ctrlaltw.png', 'Ctrl+Alt+W 打开文凡聊天',
         lambda: (d.combo('ctrl', 'alt', 'w'), time.sleep(0.9))),
        ('kbd-esc.png', 'Esc 关闭当前弹窗/窗口',
         lambda: (d.key('esc'), time.sleep(0.5))),
        ('kbd-tab.png', 'Tab 焦点切换',
         lambda: (d.key('tab'), time.sleep(0.4))),
    ]
    for fn, action, do in actions:
        do()
        im, _ = d.shot('%s-%s' % (d.env, fn))
        extra = {'panel_white': color_count(im, panel, (255, 255, 255))} if fn == 'kbd-search-type.png' else {}
        n, box, _ = diff_regions(prev, im)
        rec = {'frame': '%s-%s' % (d.env, fn), 'action': action,
               'diff_from_prev': n, 'diff_bbox': box}
        rec.update(extra)
        d.results.append(rec); print('KEYBOARD', json.dumps(rec))
        prev = im
    d.dump('/root/results_%s_keyboard.json' % d.env)


def ps2(d):
    """真实 PS/2 路径：QMP input-send-event rel（默认 1.0× macOS 加速曲线）。

    主机注入坐标与预期像素位移按 ACCEL_POINTS 计算；每次只发一个轴，避免 QMP
    多个 rel 事件在 PS/2 队列里合并成一个包造成模型歧义。请在刚启动的默认
    设置下运行；若已在设置里改过指针速度，需先恢复 1.0×。
    """
    cx, cy = d.geom()['center']
    d.move(cx, cy, 0.4)
    before, c0 = d.shot('%s-ps2-start.png' % d.env)
    # 每轴保持在 PS/2 单包范围（±127）内；QEMU 会把 -200 这类大 rel 拆成多个包，
    # 每个包分别经过 macOS 加速曲线，不能再按“总位移 -200”线性预期。
    deltas = [(100, 0), (0, 100), (-100, 0), (0, -100)]
    cur = c0[:2] if c0 else None
    ax = ay = 0
    for i, (dx, dy) in enumerate(deltas):
        ev = {'type': 'rel', 'data': {'axis': 'x' if dx else 'y', 'value': dx if dx else dy}}
        d.raw('input-send-event', {'events': [ev]})
        time.sleep(0.7)
        after, c = d.shot('%s-ps2-rel%d.png' % (d.env, i + 1))
        ix, iy, ax, ay = accel_step(dx, dy, ax, ay)
        exp = [cur[0] + ix, cur[1] + iy] if cur else None
        err = ((c[0] - exp[0]) ** 2 + (c[1] - exp[1]) ** 2) ** 0.5 if c and exp else None
        rec = {'frame': '%s-ps2-rel%d.png' % (d.env, i + 1),
               'action': 'QMP rel dx=%d dy=%d（macOS 加速 1.0×）' % (dx, dy), 'from': cur,
               'expected': exp, 'cursor': c[:2] if c else None, 'error_px': err,
               'diff_px': diff_regions(before, after)[0]}
        d.results.append(rec); print('PS2', json.dumps(rec))
        before, cur = after, (c[:2] if c else None)
    d.dump('/root/results_%s_ps2.json' % d.env)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--env', default='qemu-seabios')
    ap.add_argument('--qmp', type=int, default=4470)
    ap.add_argument('--gdb', type=int, default=1235)
    ap.add_argument('stage', choices=['baseline', 'interact', 'windows', 'keyboard', 'ps2'])
    a = ap.parse_args()
    d = Driver(a.env, a.qmp, a.gdb)
    raw_path = '/tmp/opencode/_init.png'
    d.raw('screendump', {'filename': raw_path})
    im = load(raw_path)
    d.w, d.h = im.size
    d.scale = max(1, d.w // 1280)
    if a.stage == 'keyboard':
        keyboard(d)
    else:
        globals()[a.stage](d)


if __name__ == '__main__':
    main()
