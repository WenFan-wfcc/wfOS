#!/usr/bin/env python3
"""wfOS 输入实测帧分析：光标像素定位、前后帧差分、PNG 优化。

用法：
  python3 tools/input_probe.py cursor FRAME.png [--scale 2]
  python3 tools/input_probe.py diff BEFORE.png AFTER.png [--scale 2]
  python3 tools/input_probe.py opt IN.png OUT.png
"""
import argparse
import sys
from PIL import Image, ImageChops

BLACK = (0, 0, 0)


def load(path):
    return Image.open(path).convert('RGB')


def cursor_detect(img, scale=1):
    """wfOS 光标为纯黑描边 + 纯白箭身（cur_row 形状），纯黑像素仅出现在描边。

    返回 (mx, my, bbox, black_count)；mx/my 为逻辑坐标（帧像素 / scale）。
    """
    w, h = img.size
    px = img.load()
    pts = [(x, y) for y in range(h) for x in range(w) if px[x, y] == BLACK]
    if not pts:
        return None
    min_x = min(p[0] for p in pts)
    min_y = min(p[1] for p in pts)
    max_x = max(p[0] for p in pts)
    max_y = max(p[1] for p in pts)
    return (min_x // scale + 1, min_y // scale + 1,
            (min_x, min_y, max_x, max_y), len(pts))


def diff_regions(a, b, step=4):
    """返回前后帧差异像素数、外接框与按 step 网格的聚类热点。"""
    if a.size != b.size:
        raise RuntimeError('size mismatch: %r vs %r' % (a.size, b.size))
    d = ImageChops.difference(a, b)
    px = d.load()
    w, h = d.size
    n = 0
    min_x, min_y, max_x, max_y = w, h, -1, -1
    bins = {}
    for y in range(h):
        for x in range(w):
            if px[x, y] != (0, 0, 0):
                n += 1
                if x < min_x: min_x = x
                if x > max_x: max_x = x
                if y < min_y: min_y = y
                if y > max_y: max_y = y
                k = (x // step, y // step)
                bins[k] = bins.get(k, 0) + 1
    box = (min_x, min_y, max_x, max_y) if n else None
    return n, box, sorted(bins.items(), key=lambda kv: -kv[1])[:8]


def save_opt(img, path, max_bytes=300 * 1024):
    img.save(path, format='PNG', optimize=True, compress_level=9)
    import os
    if os.path.getsize(path) > max_bytes and img.mode != 'P':
        q = img.quantize(colors=64, method=Image.Quantize.MEDIANCUT)
        q.save(path, format='PNG', optimize=True, compress_level=9)
    return os.path.getsize(path)


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest='cmd', required=True)
    p = sub.add_parser('cursor'); p.add_argument('path'); p.add_argument('--scale', type=int, default=2)
    p = sub.add_parser('diff'); p.add_argument('before'); p.add_argument('after'); p.add_argument('--scale', type=int, default=2)
    p = sub.add_parser('opt'); p.add_argument('src'); p.add_argument('dst')
    a = ap.parse_args()
    if a.cmd == 'cursor':
        r = cursor_detect(load(a.path), a.scale)
        print('NO_CURSOR' if r is None else 'mx=%d my=%d bbox=%s black=%d' % r)
    elif a.cmd == 'diff':
        n, box, bins = diff_regions(load(a.before), load(a.after))
        print('diff_px=%d bbox=%s bins=%s' % (n, box, bins))
    else:
        print('bytes=%d' % save_opt(load(a.src), a.dst))


if __name__ == '__main__':
    main()
