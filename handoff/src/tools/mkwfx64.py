#!/usr/bin/env python3
# WFX2 打包：解析 ELF64，回填 24 字节头 —— 版权所有 (c) 2026 WenFan_wfcc
import struct, sys

MAGIC = 0x32584657


def elf_info(path):
    d = open(path, 'rb').read()
    if d[:4] != b'\x7fELF' or d[4] != 2 or d[5] != 1:
        raise SystemExit('不是 ELF64 little-endian: ' + path)
    entry, = struct.unpack_from('<Q', d, 24)
    shoff, = struct.unpack_from('<Q', d, 40)
    shentsize, shnum = struct.unpack_from('<HH', d, 58)
    end = 0
    start = 1 << 63
    for i in range(shnum):
        o = shoff + i * shentsize
        stype, = struct.unpack_from('<I', d, o + 4)
        flags, = struct.unpack_from('<Q', d, o + 8)
        addr, = struct.unpack_from('<Q', d, o + 16)
        size, = struct.unpack_from('<Q', d, o + 32)
        if flags & 0x2 == 0 or stype not in (1, 8) or size == 0:
            continue
        end = max(end, addr + size)
        start = min(start, addr)
    return entry, end, start


def main():
    elf, code = sys.argv[1], sys.argv[2]
    out = sys.argv[3] if len(sys.argv) > 3 else code + '.wfx'
    entry, end, start = elf_info(elf)
    body = open(code, 'rb').read()
    pad = max(start - 0x8000000000 - 24, 0)
    mem = max(end - 0x8000000000, len(body) + pad + 24)
    mem = (mem + 0xFFF) & ~0xFFF
    with open(out, 'wb') as f:
        f.write(struct.pack('<IIQQ', MAGIC, 2, entry, mem))
        f.write(b'\0' * pad)
        f.write(body)
    print('%s: entry=0x%x mem=%d bytes=%d' % (out, entry, mem, len(body) + 24))


main()
