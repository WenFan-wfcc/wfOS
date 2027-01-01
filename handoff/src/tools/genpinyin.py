#!/usr/bin/env python3
# 生成内核拼音表（GB2312 一二级汉字 + 源码里用到的汉字，按字频排序）
# 版权所有 (c) 2026 WenFan_wfcc
import glob, sys, os
from pypinyin import pinyin, Style
from wordfreq import zipf_frequency

OUT = sys.argv[1] if len(sys.argv) > 1 else 'kernel/src/pinyin.rs'
CHATSRC = sys.argv[2] if len(sys.argv) > 2 else 'kernel/src/chat.rs'

chars = set()
for hi in range(0xA1, 0xF8):
    for lo in range(0xA1, 0xFF):
        try:
            chars.add(bytes([hi, lo]).decode('gb2312'))
        except UnicodeDecodeError:
            pass

# 源码里出现的汉字（避免新写的界面用字缺字）
for pat in ('kernel/src/*.rs',):
    for src in glob.glob(pat):
        if src.endswith('pinyin.rs'):
            continue
        try:
            t = open(src, encoding='utf-8').read()
        except UnicodeDecodeError:
            continue
        for ch in t:
            if 0x4E00 <= ord(ch) <= 0x9FFF:
                chars.add(ch)

rows = []
for ch in chars:
    if not (0x4E00 <= ord(ch) <= 0x9FFF):
        continue
    try:
        p = pinyin(ch, style=Style.NORMAL, heteronym=False, errors='ignore')[0][0]
    except Exception:
        continue
    p = p.replace('ü', 'v').replace('ǖ', 'v').replace('ǘ', 'v').replace('ǚ', 'v').replace('ǜ', 'v')
    p = ''.join(c for c in p.lower() if c.isalpha())
    if not p or len(p) > 9:
        continue
    f = zipf_frequency(ch, 'zh')
    rows.append((ch, p, f))

rows.sort(key=lambda r: (-r[2], r[0]))

with open(OUT, 'w', encoding='utf-8') as f:
    f.write('// wfOS x64 · 拼音输入法字表（自动生成，请勿手改：tools/genpinyin.py）\n')
    f.write('// 版权所有 (c) 2026 WenFan_wfcc —— 共 %d 字，按使用频率降序\n' % len(rows))
    f.write('#![allow(dead_code)]\n')
    f.write('pub static PY: [(u16, u8, [u8; 8]); %d] = [\n' % len(rows))
    line = '    '
    for ch, p, _f in rows:
        bs = list(p.encode('ascii')) + [0] * (8 - len(p))
        item = '(0x%04X, %d, [%s]), ' % (ord(ch), len(p), ','.join(str(b) for b in bs))
        if len(line) + len(item) > 96:
            f.write(line.rstrip() + '\n')
            line = '    '
        line += item
    if line.strip():
        f.write(line.rstrip() + '\n')
    f.write('];\n')

print('pinyin.rs: %d 字' % len(rows))
