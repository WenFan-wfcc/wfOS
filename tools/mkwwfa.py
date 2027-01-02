#!/usr/bin/env python3
# WFA PKG1 正式打包工具（打包 / 签名 / 自检 / 查看 / 解包）—— 版权所有 (c) 2026 WenFan_wfcc
# 用法：
#   python3 tools/mkwwfa.py build <目录> -o 输出.wfa [--sign] [--key tools/dev-signing-key.json] [--verify]
#   python3 tools/mkwwfa.py verify <包.wfa> [--allow-unsigned]
#   python3 tools/mkwwfa.py info <包.wfa>
#   python3 tools/mkwwfa.py unpack <包.wfa> -d 目标目录
import argparse
import hashlib
import json
import os
import re
import struct
import sys

MAGIC = b'WFAPKG1\x00'
HDR = 16
TAG = 32
KINDS = ('app', 'resource', 'theme', 'driver')
PERMS = ('file.read', 'file.write', 'network', 'notify', 'clipboard')
REQUIRED = ('name', 'id', 'ver', 'vendor', 'kind', 'lic', 'min_sys')
VER_RE = re.compile(r'^\d+\.\d+\.\d+$')
ID_RE = re.compile(r'^[a-z0-9][a-z0-9._-]{1,39}$')
SIG_ALG = 'rsa2048-sha256-pkcs1v15'
DI_SHA256 = bytes.fromhex('3031300d060960864801650304020105000420')


def die(msg):
    print('错误：' + msg, file=sys.stderr)
    sys.exit(1)


def key_path_default():
    env = os.environ.get('WFOS_SIGNING_KEY')
    if env and os.path.isfile(env):
        return env
    base = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    for owner in (os.path.normpath(os.path.join(base, '..', 'owner-keys', 'wfos-release-key.json')),
                  os.path.normpath(os.path.join(base, 'owner-keys', 'wfos-release-key.json'))):
        if os.path.isfile(owner):
            return owner
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), 'dev-signing-key.json')


def load_key(path):
    try:
        k = json.load(open(path, encoding='utf-8'))
        return int(k['n'], 16), int(k['e'], 16), int(k['d'], 16)
    except Exception as e:
        die('无法读取签名密钥：%s' % e)


def rsa_sign(n, d, data):
    h = hashlib.sha256(data).digest()
    k = (n.bit_length() + 7) // 8
    ps_len = k - len(DI_SHA256) - len(h) - 3
    em = b'\x00\x01' + b'\xff' * ps_len + b'\x00' + DI_SHA256 + h
    return pow(int.from_bytes(em, 'big'), d, n).to_bytes(k, 'big')


def rsa_verify(n, e, sig, data):
    k = (n.bit_length() + 7) // 8
    if len(sig) != k:
        return False
    s = int.from_bytes(sig, 'big')
    if s >= n:
        return False
    em = pow(s, e, n).to_bytes(k, 'big')
    h = hashlib.sha256(data).digest()
    ps_len = k - len(DI_SHA256) - len(h) - 3
    if ps_len < 8:
        return False
    expect = b'\x00\x01' + b'\xff' * ps_len + b'\x00' + DI_SHA256 + h
    return em == expect


def parse_manifest(path):
    meta, files = {}, []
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
    for need in REQUIRED:
        if need not in meta or not meta[need]:
            die('清单缺少必填字段 ' + need)
    if not VER_RE.match(meta['ver']):
        die('ver 必须为 主.次.修订（如 1.0.0）')
    if not VER_RE.match(meta['min_sys']):
        die('min_sys 必须为 主.次.修订')
    if not ID_RE.match(meta['id']):
        die('id 只能是小写字母数字和 . _ -，长度 2-40')
    if meta['kind'] not in KINDS:
        die('kind 只能是 ' + ' / '.join(KINDS))
    for p in [x.strip() for x in meta.get('permissions', '').split(',') if x.strip()]:
        if p not in PERMS:
            die('未知权限 ' + p + '，允许：' + ' / '.join(PERMS))
    if not files:
        die('载荷文件列表为空')
    for f in files:
        n = f.replace('\\', '/')
        if n.startswith('/') or '..' in n.split('/') or n.startswith('./'):
            die('载荷路径不允许越界：' + f)
    if meta.get('icon') and meta['icon'] not in files:
        die('icon 指向的文件未出现在载荷列表：' + meta['icon'])
    return meta, files


def build(spec_dir, out_path, sign=False, key_path=None):
    meta, names = parse_manifest(os.path.join(spec_dir, 'wfa.txt'))
    n, e, d = load_key(key_path or key_path_default())
    sig_len = (n.bit_length() + 7) // 8 if sign else 0
    hdr = ['wfa=1.1']
    order = ['name', 'id', 'ver', 'vendor', 'arch', 'kind', 'entry', 'desc', 'icon', 'lic',
             'min_sys', 'permissions', 'depends', 'date', 'server']
    for k in order:
        if k in meta and meta[k]:
            hdr.append('%s=%s' % (k, meta[k]))
    if sign:
        hdr += ['sig_alg=' + SIG_ALG, 'sig_len=%d' % sig_len]
    payload = bytearray()
    entries = []
    for rel in names:
        p = os.path.join(spec_dir, rel)
        if not os.path.isfile(p):
            die('缺少载荷文件 ' + rel)
        data = open(p, 'rb').read()
        entries.append((rel, len(data), hashlib.sha256(data).hexdigest()))
        payload += data
    hdr.append('files=%d' % len(names))
    for i, (rel, size, _h) in enumerate(entries):
        hdr.append('f%d=%s,%d' % (i, rel.replace('\\', '/'), size))
    hb = ('\n'.join(hdr) + '\n').encode('utf-8')
    body = MAGIC + struct.pack('<II', len(hb), len(payload)) + hb + bytes(payload)
    sig = rsa_sign(n, d, body) if sign else b''
    pkg = body + sig + hashlib.sha256(body + sig).digest()
    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    open(out_path, 'wb').write(pkg)
    return {'name': meta['name'], 'id': meta['id'], 'ver': meta['ver'], 'kind': meta['kind'],
            'files': len(names), 'size': len(pkg), 'sha': hashlib.sha256(pkg).hexdigest(),
            'signed': sign, 'entries': entries}


def load_pkg(path):
    data = open(path, 'rb').read()
    if len(data) < HDR + TAG:
        die('文件太短，不是 WFA 包')
    if data[:8] != MAGIC:
        die('魔数不对，不是 WFAPKG1 包')
    hl, pl = struct.unpack('<II', data[8:16])
    if hl == 0 or hl > 65536:
        die('头部长度非法')
    body_end = HDR + hl + pl
    if body_end + TAG > len(data):
        die('长度字段越界')
    try:
        hb = data[HDR:HDR + hl].decode('utf-8')
    except UnicodeDecodeError:
        die('头部不是合法 UTF-8')
    meta, files = {}, []
    for line in hb.splitlines():
        if '=' not in line:
            continue
        k, v = line.split('=', 1)
        if k.startswith('f') and k[1:].isdigit():
            files.append(v)
        else:
            meta[k] = v
    try:
        sig_len = int(meta.get('sig_len', '0'))
    except ValueError:
        die('sig_len 非法')
    if sig_len < 0 or sig_len > 1024:
        die('签名段长度非法')
    if body_end + sig_len + TAG != len(data):
        die('长度字段/签名段与实际体积不一致（包已损坏）')
    sig = data[body_end:body_end + sig_len]
    body = data[:body_end]
    ok = hashlib.sha256(data[:-TAG]).digest() == data[-TAG:]
    return meta, files, hl, pl, ok, data, sig, body


def verify_pkg(path, allow_unsigned=False):
    meta, files, hl, pl, ok, data, sig, body = load_pkg(path)
    if not ok:
        die('SHA-256 校验失败，包内容被篡改或损坏')
    for need in REQUIRED:
        if need not in meta or not meta[need]:
            die('包缺少必填清单字段 ' + need)
    if meta.get('wfa') != '1.1':
        die('不支持的 WFA 版本 ' + meta.get('wfa', '?'))
    if meta.get('kind') not in KINDS:
        die('不支持的 kind ' + meta.get('kind', '?'))
    if not VER_RE.match(meta.get('ver', '')) or not VER_RE.match(meta.get('min_sys', '')):
        die('版本号格式非法')
    if meta.get('sig_len') in (None, '0') or not sig:
        if allow_unsigned:
            return meta, files, True, False
        die('缺少签名段，拒绝安装')
    if meta.get('sig_alg') != SIG_ALG:
        die('不支持的签名算法 ' + meta.get('sig_alg', '?'))
    n, e, _d = load_key(key_path_default())
    if not rsa_verify(n, e, sig, body):
        die('签名校验失败：包被篡改或不是开发密钥签名')
    return meta, files, True, True


def cmd_info(path):
    meta, files, hl, pl, ok, data, sig, body = load_pkg(path)
    print('WFA 包信息')
    print('  名称    %s' % meta.get('name', '?'))
    print('  标识    %s' % meta.get('id', '?'))
    print('  版本    %s' % meta.get('ver', '?'))
    print('  厂商    %s' % meta.get('vendor', '?'))
    print('  类型    %s' % meta.get('kind', '?'))
    print('  最低系统 %s' % meta.get('min_sys', '?'))
    print('  权限    %s' % (meta.get('permissions', '') or '无'))
    print('  头长度  %d 字节 载荷 %d 字节 签名 %d 字节 合计 %d 字节' % (hl, pl, len(sig), len(data)))
    print('  摘要    %s' % ('SHA-256 通过' if ok else 'SHA-256 失败'))
    print('  签名    %s' % (('存在（%d B）' % len(sig)) if sig else '缺失（未签名）'))
    print('  载荷文件 %d 个' % len(files))
    for f in files:
        print('    - ' + f)


def cmd_unpack(path, out_dir):
    meta, files, _hl, _pl, _ok, data, _sig, _body = load_pkg(path)
    verify_pkg(path)
    os.makedirs(out_dir, exist_ok=True)
    off = HDR + _hl
    for f in files:
        rel, size = f.rsplit(',', 1)
        size = int(size)
        rel = rel.replace('\\', '/')
        if rel.startswith('/') or '..' in rel.split('/'):
            die('载荷路径越界，拒绝解包')
        dst = os.path.join(out_dir, rel)
        os.makedirs(os.path.dirname(dst) or out_dir, exist_ok=True)
        open(dst, 'wb').write(data[off:off + size])
        off += size
    print('已解包 %d 个文件到 %s' % (len(files), out_dir))


def main():
    ap = argparse.ArgumentParser(description='WFA PKG1 打包/签名/校验工具')
    sub = ap.add_subparsers(dest='cmd', required=True)
    b = sub.add_parser('build'); b.add_argument('dir'); b.add_argument('-o', '--output', required=True); b.add_argument('--sign', action='store_true'); b.add_argument('--key', default=None); b.add_argument('--verify', action='store_true')
    v = sub.add_parser('verify'); v.add_argument('pkg'); v.add_argument('--allow-unsigned', action='store_true')
    i = sub.add_parser('info'); i.add_argument('pkg')
    u = sub.add_parser('unpack'); u.add_argument('pkg'); u.add_argument('-d', '--dir', required=True)
    a = ap.parse_args()
    if a.cmd == 'build':
        info = build(a.dir, a.output, a.sign, a.key)
        print('已生成 %s' % a.output)
        print('  应用 %s %s（%s）kind=%s' % (info['name'], info['ver'], info['id'], info['kind']))
        print('  载荷 %d 个文件，包体积 %d 字节，%s' % (info['files'], info['size'], '已签名' if info['signed'] else '未签名'))
        print('  SHA-256 %s' % info['sha'])
        if a.verify or a.sign:
            verify_pkg(a.output)
            print('  --verify 自检通过（SHA-256 + 签名）' if a.sign else '  --verify 自检通过（SHA-256，未签名）')
    elif a.cmd == 'verify':
        meta, files, ok, signed = verify_pkg(a.pkg, a.allow_unsigned)
        print('校验通过：%s %s（%d 字节） %s' % (meta.get('name'), meta.get('ver'), os.path.getsize(a.pkg), '已签名且签名有效' if signed else '未签名'))
    elif a.cmd == 'info':
        cmd_info(a.pkg)
    elif a.cmd == 'unpack':
        cmd_unpack(a.pkg, a.dir)


if __name__ == '__main__':
    main()
