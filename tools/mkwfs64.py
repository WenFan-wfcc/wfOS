#!/usr/bin/env python3
# WFS1 组卷（x64 版）：name=path 列表 —— 版权所有 (c) 2026 WenFan_wfcc
import struct, sys, time

BS = 1024
INODE_SZ = 128
DIRENT = 32
MAGIC = 0x31534657
INODE_CNT = 64
INODE_TAB = 6
DATA_START = INODE_TAB + (INODE_CNT * INODE_SZ) // BS


class Img:
    def __init__(self, blocks):
        self.buf = bytearray(blocks * BS)
        self.blocks = blocks

    def w32(self, o, v):
        struct.pack_into('<I', self.buf, o, v & 0xFFFFFFFF)

    def w16(self, o, v):
        struct.pack_into('<H', self.buf, o, v & 0xFFFF)

    def used(self, b):
        return (self.buf[2 * BS + (b >> 3)] >> (b & 7)) & 1

    def alloc(self):
        for b in range(DATA_START, self.blocks):
            if not self.used(b):
                self.buf[2 * BS + (b >> 3)] |= 1 << (b & 7)
                return b
        raise SystemExit('空间不足')


def main():
    out = sys.argv[1]
    blocks = int(sys.argv[2])
    files = []
    for a in sys.argv[3:]:
        name, path = a.split('=', 1)
        files.append((name, open(path, 'rb').read()))
    img = Img(blocks)
    img.w32(0, MAGIC)
    img.w16(4, 1)
    img.w16(6, BS)
    img.w32(8, blocks)
    img.w32(12, INODE_CNT)
    img.w32(16, INODE_TAB)
    img.w32(20, DATA_START)
    img.w32(0x2C, 0)
    img.buf[0x2C:0x2C + 32] = b'wfos64'.ljust(32, b'\x00')
    for b in range(DATA_START):
        img.buf[2 * BS + (b >> 3)] |= 1 << (b & 7)
    root = img.alloc()
    entries = []
    idx = 2
    for name, data in files:
        nb = (len(data) + BS - 1) // BS
        blks = [img.alloc() for _ in range(nb)]
        # 大文件连续区：mkwfs64 顺序分配，无释放/碎片；要求分配结果物理连续
        if nb > 1:
            i = 1
            while i < nb:
                if blks[i] != blks[0] + i:
                    raise SystemExit('allocator not contiguous for large file %s' % name)
                i += 1
        for k, b in enumerate(blks):
            img.buf[b * BS:b * BS + len(data[k * BS:(k + 1) * BS])] = data[k * BS:(k + 1) * BS]
        o = INODE_TAB * BS + (idx - 1) * INODE_SZ
        if nb <= 30:
            img.w16(o, 1)
            img.w32(o + 4, len(data))
            for k in range(30):
                img.w32(o + 8 + k * 4, blks[k] if k < len(blks) else 0)
        else:
            img.w16(o, 2)
            img.w32(o + 4, len(data))
            img.w32(o + 8, blks[0] if nb else 0)
            img.w32(o + 12, nb)
            for k in range(2, 30):
                img.w32(o + 8 + k * 4, 0)
        img.buf[BS + (idx >> 3)] |= 1 << (idx & 7)
        entries.append((idx, name.encode()))
        idx += 1
    img.buf[BS] |= 1
    payload = bytearray(BS)
    off = 0
    for ino, name in entries:
        struct.pack_into('<IHH', payload, off, ino, 1, len(name))
        payload[off + 8:off + 8 + len(name)] = name
        off += DIRENT
    img.buf[root * BS:(root + 1) * BS] = payload
    o = INODE_TAB * BS
    img.w16(o, 2)
    img.w32(o + 4, BS)
    img.w32(o + 8, root)
    img.w32(0x1C, sum(1 for b in range(DATA_START, blocks) if not img.used(b)))
    img.w32(0x4C, sum(img.buf[0:0x4C]) & 0xFFFFFFFF)
    open(out, 'wb').write(img.buf)
    print('%s: %d 块 / %d 字节，%d 个文件' % (out, blocks, blocks * BS, len(files)))


main()
