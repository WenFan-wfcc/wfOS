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
chars = sorted(set(chars), key=ord)

rows = []
for ch in chars:
    half = ord(ch) < 0x80
    img = Image.new('L', (16, 16), 0)
    ImageDraw.Draw(img).text((0, 0 if half else -2), ch, font=ascii_font if half else cjk, fill=255)
    px = img.load()
    vals = []
    for y in range(16):
        v = 0
        for x in range(16 if not half else 8):
            if px[x, y] > 110:
                v |= 0x8000 >> x
        vals.append(v)
    rows.append('    (0x%04X, [%s]),' % (ord(ch), ', '.join('0x%04X' % v for v in vals)))

tail = open(TAIL, encoding='utf-8').read()
head = ('pub static GLYPHS: [(u32, [u16; 16]); %d] = [\n' % len(rows)) + '\n'.join(rows) + '\n];\n'
open(OUT, 'w', encoding='utf-8').write(head + tail)
print('%s: %d 字形' % (OUT, len(rows)))
