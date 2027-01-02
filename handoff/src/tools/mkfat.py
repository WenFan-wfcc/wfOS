#!/usr/bin/env python3
# -*- coding: utf-8 -*-
# wfOS x64 UEFI 启动分区（FAT12）组装 —— 版权所有 (c) 2026 WenFan_wfcc
import os, struct, sys

SEC = 512
SPC = 4
ROOT_ENT = 128
TOTAL = 4096


def fat12_set(fat, idx, val):
    off = idx + idx // 2
    if idx & 1:
        fat[off] = (fat[off] & 0x0F) | ((val << 4) & 0xF0)
        fat[off + 1] = (val >> 4) & 0xFF
    else:
        fat[off] = val & 0xFF
        fat[off + 1] = (fat[off + 1] & 0xF0) | ((val >> 8) & 0x0F)


def dirent(name, attr, cluster, size):
    e = bytearray(32)
    e[0:11] = name
    e[11] = attr
    struct.pack_into('<H', e, 26, cluster)
    struct.pack_into('<I', e, 28, size)
    return bytes(e)


def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    out = os.path.join(root, 'build', 'out')
    files = {
        b'BOOTX64 EFI': open(os.path.join(out, 'BOOTX64.EFI'), 'rb').read(),
        b'KERNEL  BIN': open(os.path.join(out, 'kernel.bin'), 'rb').read(),
        b'RAMDISK WFS': open(os.path.join(out, 'ramdisk.wfs'), 'rb').read(),
        b'IMAGE   SIG': open(os.path.join(out, 'image.sig'), 'rb').read(),
    }
    rootsec = ROOT_ENT * 32 // SEC
    # 动态计算 FAT12 大小/总扇区，支持大内存盘（如官方安装器测试）
    need_clusters = 3
    for blob in files.values():
        need_clusters += max(1, (len(blob) + SEC * SPC - 1) // (SEC * SPC))
    fatsz = 1
    while True:
        data0 = 1 + 2 * fatsz + rootsec
        total0 = data0 + need_clusters * SPC
        if ((need_clusters + 2) * 3 + 1) // 2 <= fatsz * SEC:
            break
        fatsz += 1
    total_sec = max(TOTAL, total0)
    data = 1 + 2 * fatsz + rootsec
    clusters = (total_sec - data) // SPC
    if clusters + 2 > 4080:
        sys.exit('FAT12 簇数超限')

    fat = bytearray(fatsz * SEC)
    fat12_set(fat, 0, 0xFF8)
    fat12_set(fat, 1, 0xFFF)
    nxt = 2
    blocks = {}
    # 目录：EFI(簇2) -> BOOT(簇3)，文件依次分配
    fat12_set(fat, 2, 0xFFF)
    fat12_set(fat, 3, 0xFFF)
    nxt = 4
    order = [b'BOOTX64 EFI', b'KERNEL  BIN', b'RAMDISK WFS', b'IMAGE   SIG']
    for name in order:
        blob = files[name]
        n = max(1, (len(blob) + SEC * SPC - 1) // (SEC * SPC))
        first = nxt
        for i in range(n):
            fat12_set(fat, nxt, 0xFFF if i == n - 1 else nxt + 1)
            nxt += 1
        blocks[name] = (first, blob)

    def cluster_off(c):
        return (data + (c - 2) * SPC) * SEC

    img = bytearray(total_sec * SEC)
    bs = bytearray(SEC)
    bs[0:3] = b'\xEB\x3C\x90'
    bs[3:11] = b'WFOSEFI '
    struct.pack_into('<H', bs, 11, SEC)
    bs[13] = SPC
    struct.pack_into('<H', bs, 14, 1)
    bs[16] = 2
    struct.pack_into('<H', bs, 17, ROOT_ENT)
    struct.pack_into('<H', bs, 19, total_sec)
    bs[21] = 0xF8
    struct.pack_into('<H', bs, 22, fatsz)
    struct.pack_into('<H', bs, 24, 32)
    struct.pack_into('<H', bs, 26, 64)
    bs[36] = 0x80
    bs[38] = 0x29
    struct.pack_into('<I', bs, 39, 0x57464F53)
    bs[43:54] = b'WFOSEFI    '
    bs[54:62] = b'FAT12   '
    bs[510:512] = b'\x55\xAA'
    img[0:SEC] = bs
    img[SEC:SEC * (1 + fatsz)] = fat
    img[SEC * (1 + fatsz):SEC * (1 + 2 * fatsz)] = fat

    rr = SEC * (1 + 2 * fatsz)
    img[rr:rr + 32] = dirent(b'EFI        ', 0x10, 2, 0)
    img[rr + 32:rr + 64] = dirent(b'KERNEL  BIN', 0x20, blocks[b'KERNEL  BIN'][0], len(files[b'KERNEL  BIN']))
    img[rr + 64:rr + 96] = dirent(b'RAMDISK WFS', 0x20, blocks[b'RAMDISK WFS'][0], len(files[b'RAMDISK WFS']))
    img[rr + 96:rr + 128] = dirent(b'IMAGE   SIG', 0x20, blocks[b'IMAGE   SIG'][0], len(files[b'IMAGE   SIG']))

    d = cluster_off(2)
    img[d:d + 32] = dirent(b'.          ', 0x10, 2, 0)
    img[d + 32:d + 64] = dirent(b'..         ', 0x10, 0, 0)
    img[d + 64:d + 96] = dirent(b'BOOT       ', 0x10, 3, 0)
    d = cluster_off(3)
    img[d:d + 32] = dirent(b'.          ', 0x10, 3, 0)
    img[d + 32:d + 64] = dirent(b'..         ', 0x10, 2, 0)
    img[d + 64:d + 96] = dirent(b'BOOTX64 EFI', 0x20, blocks[b'BOOTX64 EFI'][0], len(files[b'BOOTX64 EFI']))

    for name, (first, blob) in blocks.items():
        off = cluster_off(first)
        img[off:off + len(blob)] = blob

    p = os.path.join(out, 'efi.img')
    with open(p, 'wb') as f:
        f.write(img)
    print('UEFI 分区 %s：%d 字节' % (p, len(img)))


if __name__ == '__main__':
    main()
