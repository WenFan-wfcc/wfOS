#!/usr/bin/env python3
# 生成内核 16x16 字形表：ASCII + GB2312 一级汉字 —— 版权所有 (c) 2026 WenFan_wfcc
import sys
from PIL import Image, ImageDraw, ImageFont

FONT = '/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc'
OUT = sys.argv[1] if len(sys.argv) > 1 else 'kernel/src/font.rs'
TAIL = sys.argv[2] if len(sys.argv) > 2 else 'kernel/src/font_tail.rs'

cjk = ImageFont.truetype(FONT, 16)
ascii_font = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf', 13)
chars = [chr(c) for c in range(0x20, 0x7F)]
for hi in range(0xA1, 0xD8):
    for lo in range(0xA1, 0xFF):
        try:
            ch = bytes([hi, lo]).decode('gb2312')
        except UnicodeDecodeError:
            continue
        chars.append(ch)
import glob
extra = set()
for src in glob.glob('kernel/src/*.rs'):
    if src.endswith('font.rs'):
        continue
    try:
        t = open(src, encoding='utf-8').read()
    except UnicodeDecodeError:
        continue
    for ch in t:
        if ord(ch) > 0x7f and ord(ch) != 0xFEFF:
            extra.add(ch)
chars = sorted(set(chars) | extra, key=ord)

def cell(ch, half):
    if half:
        f = ascii_font
        img = Image.new('L', (28, 28), 0)
        ImageDraw.Draw(img).text((14, 14), ch, font=f, fill=255, anchor='mm')
        c = img.crop((10, 6, 18, 22))
    else:
        img = Image.new('L', (28, 28), 0)
        ImageDraw.Draw(img).text((14, 14), ch, font=cjk, fill=255, anchor='mm')
        c = img.crop((6, 6, 22, 22))
    px = c.load()
    vals = []
    for y in range(16):
        v = 0
        for x in range(c.width):
            if px[x, y] > 110:
                v |= 0x8000 >> x
        vals.append(v)
    return vals

rows = []
for ch in chars:
    half = ord(ch) < 0x80
    vals = cell(ch, half)
    rows.append('    (0x%04X, [%s]),' % (ord(ch), ', '.join('0x%04X' % v for v in vals)))

tail = open(TAIL, encoding='utf-8').read()
head = ('pub static GLYPHS: [(u32, [u16; 16]); %d] = [\n' % len(rows)) + '\n'.join(rows) + '\n];\n'
open(OUT, 'w', encoding='utf-8').write(head + tail)
print('%s: %d 字形' % (OUT, len(rows)))
