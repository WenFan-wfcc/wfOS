#!/usr/bin/env python3
# 手工构造 PE32 / PE32+ —— 版权所有 (c) 2026 WenFan_wfcc
import struct, sys


def align(v, a):
    return (v + a - 1) // a * a


def main():
    bits = int(sys.argv[1])
    code = open(sys.argv[2], 'rb').read()
    out = sys.argv[3]
    if bits == 64:
        base = 0x8000100000
        entry_rva = 0x1000
        idata_rva = 0x2000
        idata = bytearray(0x200)
        struct.pack_into('<IIIII', idata, 0, 0x2060, 0, 0, 0x2080, 0x2040)
        struct.pack_into('<QQ', idata, 0x60, 0x20A0, 0x20D0)
        idata[0x80:0x80 + 13] = b'kernel32.dll\x00'
        struct.pack_into('<H', idata, 0xA0, 0)
        idata[0xA2:0xA2 + 10] = b'WriteFile\x00'
        struct.pack_into('<H', idata, 0xD0, 0)
        idata[0xD2:0xD2 + 12] = b'ExitProcess\x00'
        nsec = 2
        optsz = 240
        lfanew = 0x40
        sect_off = lfanew + 24 + optsz
        hdr_size = align(sect_off + nsec * 40, 0x200)
        text_raw = align(len(code), 0x200)
        idata_raw = 0x200
        text_ptr = hdr_size
        idata_ptr = text_ptr + text_raw
        image_size = align(idata_rva + 0x200, 0x1000)
        f = bytearray(hdr_size + text_raw + idata_raw)
        f[0:2] = b'MZ'
        struct.pack_into('<I', f, 0x3C, lfanew)
        f[lfanew:lfanew + 4] = b'PE\x00\x00'
        struct.pack_into('<HHIIIHH', f, lfanew + 4, 0x8664, nsec, 0, 0, 0, optsz, 0x22)
        o = lfanew + 24
        struct.pack_into('<HBBIIIII', f, o, 0x20B, 1, 0, len(code), idata_raw, 0, entry_rva, 0x1000)
        struct.pack_into('<Q', f, o + 24, base)
        struct.pack_into('<II', f, o + 32, 0x1000, 0x200)
        struct.pack_into('<HHHHHH', f, o + 40, 6, 0, 0, 0, 6, 0)
        struct.pack_into('<I', f, o + 56, image_size)
        struct.pack_into('<I', f, o + 60, hdr_size)
        struct.pack_into('<H', f, o + 68, 3)
        struct.pack_into('<HH', f, o + 70, 0, 0x160)
        struct.pack_into('<QQQQ', f, o + 72, 0x100000, 0x1000, 0x100000, 0x1000)
        struct.pack_into('<I', f, o + 108, 16)
        struct.pack_into('<II', f, o + 112 + 8, idata_rva, 0x28)
        s = sect_off
        f[s:s + 8] = b'.text\x00\x00\x00'
        struct.pack_into('<IIIIIIHHI', f, s + 8, len(code), 0x1000, text_raw, text_ptr, 0, 0, 0, 0, 0x60000020)
        f[s + 40:s + 48] = b'.idata\x00\x00'
        struct.pack_into('<IIIIIIHHI', f, s + 48, 0x200, idata_rva, idata_raw, idata_ptr, 0, 0, 0, 0, 0x40000040)
        f[text_ptr:text_ptr + len(code)] = code
        f[idata_ptr:idata_ptr + 0x200] = idata
    else:
        base = 0x400000
        entry_rva = 0x1000
        idata_rva = 0x2000
        idata = bytearray(0x200)
        struct.pack_into('<IIIII', idata, 0, 0x2060, 0, 0, 0x2080, 0x2040)
        struct.pack_into('<II', idata, 0x60, 0x20A0, 0x20D0)
        idata[0x80:0x80 + 13] = b'kernel32.dll\x00'
        struct.pack_into('<H', idata, 0xA0, 0)
        idata[0xA2:0xA2 + 10] = b'WriteFile\x00'
        struct.pack_into('<H', idata, 0xD0, 0)
        idata[0xD2:0xD2 + 12] = b'ExitProcess\x00'
        nsec = 2
        optsz = 224
        lfanew = 0x40
        sect_off = lfanew + 24 + optsz
        hdr_size = align(sect_off + nsec * 40, 0x200)
        text_raw = align(len(code), 0x200)
        idata_raw = 0x200
        text_ptr = hdr_size
        idata_ptr = text_ptr + text_raw
        image_size = align(idata_rva + 0x200, 0x1000)
        f = bytearray(hdr_size + text_raw + idata_raw)
        f[0:2] = b'MZ'
        struct.pack_into('<I', f, 0x3C, lfanew)
        f[lfanew:lfanew + 4] = b'PE\x00\x00'
        struct.pack_into('<HHIIIHH', f, lfanew + 4, 0x14C, nsec, 0, 0, 0, optsz, 0x102)
        o = lfanew + 24
        struct.pack_into('<HBBIIIIII', f, o, 0x10B, 2, 0, len(code), idata_raw, 0, entry_rva, 0x1000, 0)
        struct.pack_into('<I', f, o + 28, base)
        struct.pack_into('<II', f, o + 32, 0x1000, 0x200)
        struct.pack_into('<HHHHHH', f, o + 40, 4, 0, 0, 0, 4, 0)
        struct.pack_into('<I', f, o + 56, image_size)
        struct.pack_into('<I', f, o + 60, hdr_size)
        struct.pack_into('<H', f, o + 68, 3)
        struct.pack_into('<HH', f, o + 70, 0, 0)
        struct.pack_into('<IIII', f, o + 72, 0x100000, 0x1000, 0x100000, 0x1000)
        struct.pack_into('<I', f, o + 92, 16)
        struct.pack_into('<II', f, o + 104, idata_rva, 0x28)
        s = sect_off
        f[s:s + 8] = b'.text\x00\x00\x00'
        struct.pack_into('<IIIIIIHHI', f, s + 8, len(code), 0x1000, text_raw, text_ptr, 0, 0, 0, 0, 0x60000020)
        f[s + 40:s + 48] = b'.idata\x00\x00'
        struct.pack_into('<IIIIIIHHI', f, s + 48, 0x200, idata_rva, idata_raw, idata_ptr, 0, 0, 0, 0, 0x40000040)
        f[text_ptr:text_ptr + len(code)] = code
        f[idata_ptr:idata_ptr + 0x200] = idata
    open(out, 'wb').write(bytes(f))
    print('%s: %d 字节（PE%d）' % (out, len(f), bits))


main()
