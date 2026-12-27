#!/usr/bin/env python3
# -*- coding: utf-8 -*-
# wfOS x64 镜像组装 —— 版权所有 (c) 2026 WenFan_wfcc
# 布局：扇区0=MBR, 扇区1..8=stage2, 扇区9=镜像头, 10..=内核, 之后=WFS 内存盘
import os, struct, io, subprocess

X64 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROOT = os.path.dirname(X64)
SRC = os.path.join(X64, 'boot', 'src')
OUT = os.path.join(X64, 'build', 'out')
FLOPPY = 1474560
STAGE2 = 8


def read(p, default=None):
    try:
        with open(p, 'rb') as f:
            return f.read()
    except FileNotFoundError:
        if default is None:
            raise SystemExit('缺少文件: ' + p)
        return default


def nasm(src, dst, fmt='bin'):
    subprocess.check_call(['nasm', '-f', fmt, '-o', dst, src])


def main():
    os.makedirs(OUT, exist_ok=True)
    mbr_bin = os.path.join(OUT, 'mbr.bin')
    st2_bin = os.path.join(OUT, 'stage2.bin')
    nasm(os.path.join(SRC, 'mbr.asm'), mbr_bin)
    nasm(os.path.join(SRC, 'stage2.asm'), st2_bin)
    boot = read(mbr_bin)
    stage2 = read(st2_bin)
    kernel = read(os.path.join(OUT, 'kernel.bin'))
    ramdisk = read(os.path.join(OUT, 'ramdisk.wfs'), b'\0' * 65536)
    assert len(boot) == 512, 'mbr.bin 必须 512 字节'
    if len(stage2) > STAGE2 * 512:
        raise SystemExit('stage2 超出 8 扇区：%d' % len(stage2))
    stage2 += b'\0' * (STAGE2 * 512 - len(stage2))

    ksect = (len(kernel) + 511) // 512
    rsect = (len(ramdisk) + 511) // 512
    klba = 1 + STAGE2 + 1
    rlba = klba + ksect
    hdr = struct.pack('<8I', 0x34464857, 2, klba, ksect, rlba, rsect, len(kernel), len(ramdisk))
    hdr += b'\0' * (512 - len(hdr))

    img = bytearray()
    img += boot
    img += stage2
    img += hdr
    img += kernel + b'\0' * (ksect * 512 - len(kernel))
    img += ramdisk + b'\0' * (rsect * 512 - len(ramdisk))
    if len(img) > FLOPPY:
        raise SystemExit('镜像超出 1.44MB：%d 字节（内核 %d + 内存盘 %d）' % (len(img), len(kernel), len(ramdisk)))
    img += b'\0' * (FLOPPY - len(img))

    imgp = os.path.join(OUT, 'wfos64.img')
    with open(imgp, 'wb') as f:
        f.write(img)
    print('软盘镜像 %s：%d 字节（内核 %d 字节 / %d 扇区）' % (imgp, len(img), len(kernel), ksect))

    try:
        import pycdlib
    except ImportError:
        print('未安装 pycdlib，跳过 ISO')
        return
    iso = pycdlib.PyCdlib()
    iso.new(interchange_level=3, rock_ridge='1.09', joliet=3, vol_ident='WFOS_X64')
    iso.add_fp(io.BytesIO(img), len(img), '/WFOS.IMG;1', rr_name='wfos.img', joliet_path='/wfos.img')
    iso.add_eltorito('/WFOS.IMG;1', '/BOOT.CAT;1', media_name='floppy', platform_id=0, bootable=True)
    for name, path in (('README.TXT', 'docs/README.txt'), ('LICENSE.TXT', 'LICENSE')):
        p = os.path.join(ROOT, path)
        if os.path.exists(p):
            data = read(p)
            iso.add_fp(io.BytesIO(data), len(data), '/%s;1' % name, rr_name=name.lower(), joliet_path='/' + name.lower())
    isop = os.path.join(OUT, 'wfos-x64.iso')
    iso.write(isop)
    iso.close()
    print('ISO 镜像 %s（%d 字节）' % (isop, os.path.getsize(isop)))


if __name__ == '__main__':
    main()
