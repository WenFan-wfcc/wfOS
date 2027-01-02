#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""用 owner 发布私钥签系统镜像清单（内核 + 内存盘），供 UEFI 引导器在启动时验签/量测。

用法：python3 tools/sign_image_manifest.py KERNEL.bin RAMDISK.wfs OUT/image.sig
清单是纯文本 key=value，签名 RSA-2048 PKCS#1 v1.5 SHA-256，覆盖清单原文。
"""
import hashlib
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mkwwfa

MAGIC = b'WFIMG001'
VERSION = 1


def main():
    if len(sys.argv) != 4:
        print('usage: sign_image_manifest.py KERNEL.bin RAMDISK.wfs OUT/image.sig', file=sys.stderr)
        return 2
    kp, rp, outp = sys.argv[1], sys.argv[2], sys.argv[3]
    kb = open(kp, 'rb').read()
    rb = open(rp, 'rb').read()
    payload = (
        'format=WFIMG001\n'
        'kernel_sha256=%s\n'
        'kernel_size=%d\n'
        'ramdisk_sha256=%s\n'
        'ramdisk_size=%d\n'
        % (hashlib.sha256(kb).hexdigest(), len(kb), hashlib.sha256(rb).hexdigest(), len(rb))
    ).encode('ascii')
    key_path = mkwwfa.key_path_default()
    if os.path.basename(key_path) == 'dev-signing-key.json':
        print('[img-sign] 警告：未找到 owner 密钥，使用开发密钥签镜像清单；UEFI 引导器只信 owner 公钥，会拒绝启动', file=sys.stderr)
    n, e, d = mkwwfa.load_key(key_path)
    sig = mkwwfa.rsa_sign(n, d, payload)
    blob = MAGIC + struct.pack('<II', VERSION, len(payload)) + payload + sig
    os.makedirs(os.path.dirname(os.path.abspath(outp)), exist_ok=True)
    with open(outp, 'wb') as f:
        f.write(blob)
    print('[img-sign] kernel=%d sha=%s ramdisk=%d sha=%s -> %s (%d B)'
          % (len(kb), hashlib.sha256(kb).hexdigest()[:16], len(rb), hashlib.sha256(rb).hexdigest()[:16],
             os.path.basename(outp), len(blob)), file=sys.stderr)
    return 0


if __name__ == '__main__':
    sys.exit(main())
