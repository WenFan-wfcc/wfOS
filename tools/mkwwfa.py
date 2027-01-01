#!/usr/bin/env python3
# WFA 原生应用包工具（打包 / 查看 / 校验 / 解包）—— 版权所有 (c) 2026 WenFan_wfcc
#
# 用法：
#   python3 tools/mkwwfa.py build <目录> -o 输出.wfa
#   python3 tools/mkwwfa.py info <包.wfa>
#   python3 tools/mkwwfa.py verify <包.wfa>
#   python3 tools/mkwwfa.py unpack <包.wfa> -d 目标目录
#
# 包结构（WFA 1.0）：
#   0   8  魔数 "WFAPKG1\0"
#   8   4  u32 LE 头长度 hl
#   12  4  u32 LE 载荷长度 pl
#   16  hl 头（UTF-8，key=value 每行一个）
#   16+hl pl 载荷（按头里 f0..fn 的顺序首尾相接）
#   末尾 32  SHA-256(前面全部字节)
import hashlib
import os
import struct
import sys

MAGIC = b'WFAPKG1\x00'
HDR = 16
TAG = 32
KINDS = ('resource', 'module', 'wfx', 'driver', 'theme')


def die(msg):
    print('错误：' + msg, file=sys.stderr)
    sys.exit(1)


def read_manifest(spec_dir):
    path = os.path.join(spec_dir, 'wfa.txt')
    if not os.path.exists(path):
        die('目录里缺少 wfa.txt 清单')
    meta = {}
    files = []
    section = 'meta'
    for raw in open(path, encoding='utf-8').read().splitlines():
        line = raw.strip()
        if not line or line.startswith('#'):
            continue
        if line in ('payload:', '[payload]'):
            section = 'payload'
            continue
        if section == 'meta':
            if '=' not in line:
                die('清单行格式应为 key=value：' + line)
            k, v = line.split('=', 1)
            meta[k.strip()] = v.strip()
        else:
            files.append(line)
    for need in ('name', 'id', 'ver'):
        if need not in meta:
            die('清单缺少必需字段 ' + need)
    if 'kind' in meta and meta['kind'] not in KINDS:
        die('kind 只能是 ' + ' / '.join(KINDS))
    if not files:
        die('载荷文件列表为空')
    return meta, files


def build(spec_dir, out_path):
    meta, names = read_manifest(spec_dir)
    hdr = ['wfa=1']
    order = ['name', 'id', 'ver', 'vendor', 'arch', 'kind', 'entry', 'lic', 'date', 'server']
    for k in order:
        if k in meta:
            hdr.append('%s=%s' % (k, meta[k]))
    payload = bytearray()
    entries = []
    for i, rel in enumerate(names):
        p = os.path.join(spec_dir, rel)
        if not os.path.isfile(p):
            die('缺少载荷文件 ' + rel)
        data = open(p, 'rb').read()
        entries.append((rel, len(data), hashlib.sha256(data).hexdigest()[:16]))
        payload += data
    hdr.append('files=%d' % len(names))
    for i, (rel, size, _h) in enumerate(entries):
        hdr.append('f%d=%s,%d' % (i, rel, size))
    hb = ('\n'.join(hdr) + '\n').encode('utf-8')
    body = MAGIC + struct.pack('<II', len(hb), len(payload)) + hb + bytes(payload)
    pkg = body + hashlib.sha256(body).digest()
    open(out_path, 'wb').write(pkg)
    return {
        'name': meta['name'],
        'id': meta['id'],
        'ver': meta['ver'],
        'files': len(names),
        'size': len(pkg),
        'sha': hashlib.sha256(body).hexdigest(),
        'entries': entries,
    }


def load(path):
    data = open(path, 'rb').read()
    if len(data) < HDR + TAG:
        die('文件太短，不是 WFA 包')
    if data[:8] != MAGIC:
        die('魔数不对，不是 WFA 包')
    hl, pl = struct.unpack('<II', data[8:16])
    if HDR + hl + pl + TAG != len(data):
        die('长度字段与实际体积不一致（包已损坏）')
    hb = data[HDR:HDR + hl].decode('utf-8', 'replace')
    body = data[:-TAG]
    digest = hashlib.sha256(body).digest()
    ok = digest == data[-TAG:]
    meta = {}
    files = []
    for line in hb.splitlines():
        if '=' not in line:
            continue
        k, v = line.split('=', 1)
        if k.startswith('f') and k[1:].isdigit():
            files.append(v)
        else:
            meta[k] = v
    return meta, files, hl, pl, ok, data


def cmd_info(path):
    meta, files, hl, pl, ok, data = load(path)
    print('WFA 包信息')
    print('  名称    %s' % meta.get('name', '?'))
    print('  标识    %s' % meta.get('id', '?'))
    print('  版本    %s' % meta.get('ver', '?'))
    print('  厂商    %s' % meta.get('vendor', '?'))
    print('  平台    %s' % meta.get('arch', '?'))
    print('  类型    %s' % meta.get('kind', '?'))
    print('  许可    %s' % meta.get('lic', '?'))
    print('  头长度  %d 字节 载荷 %d 字节 合计 %d 字节' % (hl, pl, len(data)))
    print('  校验    %s' % ('SHA-256 通过' if ok else 'SHA-256 失败'))
    print('  载荷文件 %d 个' % len(files))
    for f in files:
        print('    - ' + f)


def cmd_verify(path):
    meta, _files, _hl, _pl, ok, data = load(path)
    if not ok:
        die('SHA-256 校验失败')
    print('SHA-256 校验通过：%s %s（%d 字节）' % (meta.get('name', '?'), meta.get('ver', '?'), len(data)))


def cmd_unpack(path, out_dir):
    meta, files, _hl, _pl, ok, data = load(path)
    if not ok:
        die('SHA-256 校验失败，拒绝解包')
    os.makedirs(out_dir, exist_ok=True)
    off = HDR + _hl
    for f in files:
        rel, size = f.rsplit(',', 1)
        size = int(size)
        dst = os.path.join(out_dir, rel)
        os.makedirs(os.path.dirname(dst) or out_dir, exist_ok=True)
        open(dst, 'wb').write(data[off:off + size])
        off += size
    print('已解包 %d 个文件到 %s' % (len(files), out_dir))


def main():
    if len(sys.argv) < 3:
        print(__doc__ or '用法见文件头注释')
        sys.exit(2)
    cmd = sys.argv[1]
    if cmd == 'build':
        out = None
        args = sys.argv[3:]
        if '-o' in args:
            i = args.index('-o')
            out = args[i + 1]
        spec = sys.argv[2]
        if not out:
            die('缺少 -o 输出文件名')
        info = build(spec, out)
        print('已生成 %s' % out)
        print('  应用 %s %s（%s）' % (info['name'], info['ver'], info['id']))
        print('  载荷 %d 个文件，包体积 %d 字节' % (info['files'], info['size']))
        print('  SHA-256 %s' % info['sha'])
    elif cmd == 'info':
        cmd_info(sys.argv[2])
    elif cmd == 'verify':
        cmd_verify(sys.argv[2])
    elif cmd == 'unpack':
        d = None
        args = sys.argv[3:]
        if '-d' in args:
            i = args.index('-d')
            d = args[i + 1]
        if not d:
            die('缺少 -d 目标目录')
        cmd_unpack(sys.argv[2], d)
    else:
        die('未知子命令 ' + cmd)


if __name__ == '__main__':
    main()
