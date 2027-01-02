#!/usr/bin/env python3
# -*- coding: utf-8 -*-
# wfOS x64 镜像组装 —— 版权所有 (c) 2026 WenFan_wfcc
# 软盘/硬盘镜像：扇区0=MBR(FAT12 BPB)，1..9=FAT1，10..18=FAT2，19..32=根目录，33..=stage2+镜像头+内核+内存盘
# 光盘镜像：El Torito no-emulation，引导扇区单独占一块，载荷块号由目录项回填
import os, struct, io, subprocess

X64 = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROOT = os.path.dirname(X64)
SRC = os.path.join(X64, 'boot', 'src')
OUT = os.path.join(X64, 'build', 'out')
FLOPPY = 1474560
MAGIC = 0x34464857
STAGE2 = 16
HDR_SECS = 4
DATA_LBA = 33
FAT_SECS = 9
ROOT_SECS = 14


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


def mk_hdr(klba, unit, klen, rlen):
    kn = (klen + unit - 1) // unit
    rn = (rlen + unit - 1) // unit
    h = struct.pack('<8I', MAGIC, 2, klba, kn, klba + kn, rn, klen, rlen)
    return h + b'\0' * (HDR_SECS * 512 - len(h))


def pad_to(b, n):
    return b + b'\0' * ((-len(b)) % n)


def find_extent(isop, name):
    with open(isop, 'rb') as f:
        f.seek(16 * 2048)
        pvd = f.read(2048)
        root = pvd[156:190]
        rlba = struct.unpack('<I', root[2:6])[0]
        rlen = struct.unpack('<I', root[10:14])[0]
        f.seek(rlba * 2048)
        dirb = f.read((rlen + 2047) // 2048 * 2048)
    off = 0
    while off + 33 <= len(dirb):
        ln = dirb[off]
        if ln == 0:
            off = (off // 2048 + 1) * 2048
            continue
        rec = dirb[off:off + ln]
        nl = rec[32]
        if nl and bytes(rec[33:33 + nl]).upper().startswith(name):
            return struct.unpack('<I', rec[2:6])[0]
        off += ln
    return None


def main():
    os.makedirs(OUT, exist_ok=True)
    mbr_bin = os.path.join(OUT, 'mbr.bin')
    st2_bin = os.path.join(OUT, 'stage2.bin')
    nasm(os.path.join(SRC, 'mbr.asm'), mbr_bin)
    nasm(os.path.join(SRC, 'mbrh.asm'), os.path.join(OUT, 'mbrh.bin'))
    nasm(os.path.join(SRC, 'stage2.asm'), st2_bin)
    boot = read(mbr_bin)
    stage2 = read(st2_bin)
    kernel = read(os.path.join(OUT, 'kernel.bin'))
    ramdisk = read(os.path.join(OUT, 'ramdisk.wfs'), b'\0' * 65536)
    assert len(boot) == 512, 'mbr.bin 必须 512 字节'
    if len(stage2) > STAGE2 * 512:
        raise SystemExit('stage2 超出 %d 扇区：%d' % (STAGE2, len(stage2)))
    stage2 += b'\0' * (STAGE2 * 512 - len(stage2))

    d_klba = DATA_LBA + STAGE2 + HDR_SECS
    hdr_disk = mk_hdr(d_klba, 512, len(kernel), len(ramdisk))
    payload_disk = stage2 + hdr_disk + pad_to(kernel, 512) + pad_to(ramdisk, 512)
    fat = bytearray(512 * FAT_SECS)
    fat[0:3] = b'\xF0\xFF\xFF'
    img = bytearray()
    img += boot
    img += fat * 2
    img += bytes(512 * ROOT_SECS)
    img += payload_disk
    if len(img) > FLOPPY:
        print('跳过软盘镜像：载荷 %d 字节超过 1.44MB（内核 %d + 内存盘 %d），仅生成光盘镜像' % (len(img), len(kernel), len(ramdisk)))
    else:
        img += b'\0' * (FLOPPY - len(img))
        imgp = os.path.join(OUT, 'wfos64.img')
        with open(imgp, 'wb') as f:
            f.write(img)
        print('软盘镜像 %s：%d 字节（内核 %d / 内存盘 %d）' % (imgp, len(img), len(kernel), len(ramdisk)))

    hdr_cd = mk_hdr(0, 2048, len(kernel), len(ramdisk))
    payload_cd = stage2 + hdr_cd + pad_to(kernel, 2048) + pad_to(ramdisk, 2048)

    try:
        import pycdlib
    except ImportError:
        print('未安装 pycdlib，跳过 ISO')
        return
    iso = pycdlib.PyCdlib()
    iso.new(interchange_level=3, rock_ridge='1.09', joliet=3, vol_ident='WFOS_X64')
    iso.add_fp(io.BytesIO(boot), len(boot), '/WFOS.BIN;1', rr_name='wfos.bin', joliet_path='/wfos.bin')
    iso.add_fp(io.BytesIO(payload_cd), len(payload_cd), '/WFOS.IMG;1', rr_name='wfos.img', joliet_path='/wfos.img')
    iso.add_eltorito('/WFOS.BIN;1', '/BOOT.CAT;1', media_name='noemul', platform_id=0, bootable=True)
    for name, path in (('README.TXT', 'docs/README.txt'), ('LICENSE.TXT', 'LICENSE')):
        p = os.path.join(ROOT, path)
        if os.path.exists(p):
            data = read(p)
            iso.add_fp(io.BytesIO(data), len(data), '/%s;1' % name, rr_name=name.lower(), joliet_path='/' + name.lower())
    isop = os.path.join(OUT, 'wfos-x64.iso')
    iso.write(isop)
    iso.close()

    cd_base = find_extent(isop, b'WFOS.IMG')
    if cd_base is None:
        raise SystemExit('ISO 中未找到 WFOS.IMG')
    hdr_off = STAGE2 * 512
    hdr_cd = mk_hdr(cd_base + hdr_off // 2048 + 1, 2048, len(kernel), len(ramdisk))
    with open(isop, 'r+b') as f:
        f.seek(cd_base * 2048 + hdr_off)
        f.write(hdr_cd)
        f.seek(17 * 2048)
        br = f.read(2048)
        cat_lba = struct.unpack('<I', br[0x47:0x4B])[0]
        f.seek(cat_lba * 2048)
        cat = bytearray(f.read(128))
        il_lba = struct.unpack('<I', cat[0x28:0x2C])[0]
        f.seek(il_lba * 2048)
        mb = bytearray(f.read(512))
        pos = bytes(mb).find(b'CDB')
        if pos < 0:
            raise SystemExit('引导扇区缺少 CDB 标记')
        struct.pack_into('<I', mb, pos + 3, cd_base)
        f.seek(il_lba * 2048)
        f.write(mb)
    print('光盘载荷 LBA %d（镜像头块 %d），引导镜像 LBA %d' % (cd_base, cd_base + hdr_off // 2048, il_lba))

    efi = read(os.path.join(OUT, 'efi.img'), b'')
    if efi:
        mbrh = read(os.path.join(OUT, 'mbrh.bin'))
        with open(isop, 'r+b') as f:
            f.seek(17 * 2048)
            br = f.read(2048)
            cat_lba = struct.unpack('<I', br[0x47:0x4B])[0]
            f.seek(cat_lba * 2048)
            cat = bytearray(f.read(128))
            il2 = struct.unpack('<I', cat[0x28:0x2C])[0]
            f.seek(0, 2)
            pos = f.tell()
            pad = (-pos) % 2048
            f.write(b'\0' * pad)
            efi_blk = (pos + pad) // 2048
            efi_lba = efi_blk * 4
            f.write(efi)
            h = bytearray(32)
            h[0] = 0x91
            h[1] = 0xEF
            struct.pack_into('<H', h, 2, 1)
            h[30:32] = b'\x55\xAA'
            cat[0x40:0x60] = h
            e = bytearray(32)
            e[0] = 0x88
            e[1] = 0
            struct.pack_into('<H', e, 6, min(len(efi) // 512, 0xFFFF))
            struct.pack_into('<I', e, 8, efi_blk)
            cat[0x60:0x80] = e
            f.seek(cat_lba * 2048)
            f.write(cat)
            mbr = bytearray(mbrh) + bytearray(66)
            p1, p2 = 0x1BE, 0x1CE
            mbr[p1] = 0x80
            mbr[p1 + 1:p1 + 4] = b'\x01\x01\x00'
            mbr[p1 + 4] = 0xEF
            mbr[p1 + 5:p1 + 8] = b'\xFE\xFF\xFF'
            struct.pack_into('<I', mbr, p1 + 8, efi_lba)
            struct.pack_into('<I', mbr, p1 + 12, len(efi) // 512)
            mbr[p2 + 1:p2 + 4] = b'\x01\x01\x00'
            mbr[p2 + 4] = 0x01
            mbr[p2 + 5:p2 + 8] = b'\xFE\xFF\xFF'
            struct.pack_into('<I', mbr, p2 + 8, il2)
            struct.pack_into('<I', mbr, p2 + 12, 1)
            mbr[510:512] = b'\x55\xAA'
            f.seek(efi_lba * 512 + 28)
            f.write(struct.pack('<I', efi_lba))
            f.seek(0)
            f.write(mbr)
        print('混合引导已写入：EFI LBA %d（2048 字节块，即 %d 号 512 扇区）/ BIOS 引导镜像 LBA %d' % (efi_blk, efi_lba, il2))

    n = os.path.getsize(isop) // 2048
    with open(isop, 'r+b') as f:
        f.seek(16 * 2048 + 80)
        f.write(struct.pack('<I', n))
        f.write(struct.pack('>I', n))
    print('卷大小已修正为 %d 个 2048 扇区' % n)


if __name__ == '__main__':
    main()
