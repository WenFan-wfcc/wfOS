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
import os
import sys
import time

sys.path.insert(0, os.path.dirname(__file__))
from wfos_auto import QMP
from input_probe import cursor_detect, diff_regions, load, save_opt

EV = 'docs/evidence-input'


class Driver:
    def __init__(self, env, qmp=4470, gdb=1235):
        self.env = env
        self.q = QMP('127.0.0.1', qmp)
        self.gdb_port = gdb
        self.results = []
        self.scale = 2
        self.w = 2560
        self.h = 1600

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

    def drag(self, x0, y0, x1, y1, steps=10, delay=0.08):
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

    def shot(self, name, stable=True, retries=14):
        path = os.path.join(EV, name)
        for i in range(retries):
            self.raw('screendump', {'filename': '/tmp/opencode/_cap.png'})
            img = load('/tmp/opencode/_cap.png')
            self.w, self.h = img.size
            self.scale = max(1, self.w // 1280)
            if not stable or cursor_detect(img, self.scale):
                break
            time.sleep(0.35)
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
        keys = [{'type': 'qcode', 'data': {'alt': 'alt_l', 'ctrl': 'ctrl_l', 'win': 'win_l',
                                           'shift': 'shift_l'}.get(n, n)} for n in names]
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
    pts = [('start', None), ('100x100', (100, 100)), ('center', (640, 400)), ('bottomright', (1270, 750))]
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
    path = [(120, 120), (1100, 120), (1100, 700), (120, 700), (640, 400), (300, 250), (900, 600), (640, 400)]
    for x, y in path:
        d.abs_inject(x, y, 0)
        time.sleep(0.04)
    time.sleep(0.5)
    d.check_pos('%s-mouse-rapid.png' % d.env, 640, 400, note='8 步连续快速移动后的终点')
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
    # 1 开始菜单
    d.move(480, 777)
    b, _ = d.shot('%s-click-start-before.png' % d.env)
    d.press(480, 777)
    a, _ = d.shot('%s-click-start-after.png' % d.env)
    rec = {'frame': '%s-click-start-after.png' % d.env, 'action': '点击开始按钮 (480,777)',
           'panel_white_before': color_count(b, (680, 488, 1880, 1488), (255, 255, 255)),
           'panel_white_after': color_count(a, (680, 488, 1880, 1488), (255, 255, 255)),
           'diff_px': diff_regions(b, a)[0]}
    d.results.append(rec); print('INTERACT', json.dumps(rec))
    # 2 桌面图标选中：Esc 关开始菜单后点首格图标 (56,56)
    d.key('esc')
    time.sleep(0.3)
    d.move(56, 56)
    b, _ = d.shot('%s-click-icon-before.png' % d.env)
    d.press(56, 56)
    a, _ = d.shot('%s-click-icon-after.png' % d.env)
    rec = {'frame': '%s-click-icon-after.png' % d.env, 'action': '点击首格桌面图标 (56,56)',
           'hover_before': color_count(b, (16, 16, 208, 208), (237, 244, 252)),
           'selected_after': color_count(a, (16, 16, 208, 208), (215, 233, 250)),
           'diff_px': diff_regions(b, a)[0]}
    d.results.append(rec); print('INTERACT', json.dumps(rec))
    d.dump('/root/results_%s_interact.json' % d.env)


def windows(d):
    # 打开第一个任务栏应用（文件管理器，窗口 700x460 @ (305,84)）
    d.press(564, 777)
    time.sleep(0.9)
    b, _ = d.shot('%s-drag-title-before.png' % d.env)
    wb = color_bbox(b, (22, 163, 74), (0, 0, 2560, 1500))
    d.drag(655, 100, 455, 200, steps=12)
    a, _ = d.shot('%s-drag-title-after.png' % d.env)
    wa = color_bbox(a, (22, 163, 74), (0, 0, 2560, 1500))
    rec = {'frame': '%s-drag-title-after.png' % d.env, 'action': '按住标题栏从 (655,100) 拖到 (455,200)',
           'window_border_before': wb, 'window_border_after': wa,
           'expected_delta': [-200, 100],
           'actual_delta': [wa[0] - wb[0], wa[1] - wb[1]] if wb and wa else None}
    d.results.append(rec); print('WINDOW', json.dumps(rec))
    # 任务栏切换：点第二个任务栏图标 (616,777)
    d.press(616, 777)
    time.sleep(0.8)
    sw, _ = d.shot('%s-taskbar-switch-after.png' % d.env)
    rec = {'frame': '%s-taskbar-switch-after.png' % d.env, 'action': '点击任务栏第二个图标 (616,777)',
           'diff_px': diff_regions(a, sw)[0], 'diff_bbox': diff_regions(a, sw)[1]}
    d.results.append(rec); print('WINDOW', json.dumps(rec))
    # 滚轮：回到第一个窗口（设置列表）——通过 Win+X 打开设置窗口
    d.combo('win_l', 'x')
    time.sleep(0.8)
    wb2, _ = d.shot('%s-wheel-before.png' % d.env)
    for _ in range(4):
        d.raw('input-send-event', {'events': [{'type': 'wheel', 'data': {'axis': 'y', 'value': -120}}]})
        time.sleep(0.15)
    time.sleep(0.5)
    wa2, _ = d.shot('%s-wheel-after.png' % d.env)
    rec = {'frame': '%s-wheel-after.png' % d.env, 'action': 'QMP wheel dy=-120 x4',
           'diff_px': diff_regions(wb2, wa2)[0], 'diff_bbox': diff_regions(wb2, wa2)[1]}
    d.results.append(rec); print('WINDOW', json.dumps(rec))
    d.dump('/root/results_%s_windows.json' % d.env)


def keyboard(d):
    # 1 开始菜单搜索打字
    d.key('win_l'); time.sleep(0.4)
    d.type_text('set')
    d.shot('%s-kbd-search-type.png' % d.env)
    # 2 方向键选择 + 回车打开
    d.key('down'); d.key('ret'); time.sleep(0.6)
    d.shot('%s-kbd-search-enter.png' % d.env)
    # 3 Alt+Tab 切窗
    d.combo('alt_l', 'tab'); time.sleep(0.5)
    d.shot('%s-kbd-alttab.png' % d.env)
    # 4 Ctrl+Alt+W 打开文凡聊天
    d.combo('ctrl_l', 'alt_l', 'w'); time.sleep(0.9)
    d.shot('%s-kbd-ctrlaltw.png' % d.env)
    # 5 Esc 关闭弹窗
    d.key('esc'); time.sleep(0.5)
    d.shot('%s-kbd-esc.png' % d.env)
    # 6 Tab 焦点切换
    d.key('tab'); time.sleep(0.4)
    d.shot('%s-kbd-tab.png' % d.env)
    d.dump('/root/results_%s_keyboard.json' % d.env)


def ps2(d):
    """真实 PS/2 路径：QMP input-send-event rel。"""
    d.move(640, 400, 0.4)
    before, c0 = d.shot('%s-ps2-start.png' % d.env)
    deltas = [(100, 0), (0, 100), (-200, -100)]
    cur = c0[:2] if c0 else None
    for i, (dx, dy) in enumerate(deltas):
        d.raw('input-send-event', {'events': [{'type': 'rel', 'data': {'axis': 'x', 'value': dx}},
                                              {'type': 'rel', 'data': {'axis': 'y', 'value': dy}}]})
        time.sleep(0.7)
        after, c = d.shot('%s-ps2-rel%d.png' % (d.env, i + 1))
        exp = [cur[0] + dx, cur[1] + dy] if cur else None
        err = ((c[0] - exp[0]) ** 2 + (c[1] - exp[1]) ** 2) ** 0.5 if c and exp else None
        rec = {'frame': '%s-ps2-rel%d.png' % (d.env, i + 1),
               'action': 'QMP rel dx=%d dy=%d' % (dx, dy), 'from': cur,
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
    if a.stage == 'keyboard':
        keyboard(d)
    else:
        globals()[a.stage](d)


if __name__ == '__main__':
    main()
