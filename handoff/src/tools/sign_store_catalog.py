#!/usr/bin/env python3
"""用 owner 发布私钥签商店三层目录，生成内核可嵌入的 Rust 文件。"""
import os
import sys
import textwrap

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import mkwwfa


def main():
    if len(sys.argv) != 3:
        print('usage: sign_store_catalog.py CATALOG.txt OUT.rs', file=sys.stderr)
        return 2
    src, out = sys.argv[1], sys.argv[2]
    data = open(src, 'rb').read()
    key_path = mkwwfa.key_path_default()
    if os.path.basename(key_path) == 'dev-signing-key.json':
        print('[catalog-sign] 警告：未找到 owner 密钥，使用开发密钥签目录；生产内核会拒绝', file=sys.stderr)
    n, e, d = mkwwfa.load_key(key_path)
    sig = mkwwfa.rsa_sign(n, d, data)
    text = data.decode('utf-8')
    if '"#' in text:
        raise SystemExit('catalog 含非法序列 "#')
    arr = textwrap.fill(', '.join(str(x) for x in sig), 96, initial_indent='    ', subsequent_indent='    ')
    rs = (
        '// 由 tools/sign_store_catalog.py 生成，勿手改。\n'
        '// 目录签名与 WFA/驱动清单相同：内核只认 owner 发布公钥。\n'
        'pub const CATALOG: &str = r#"' + text + '"#;\n'
        'pub const CATALOG_SIG: [u8; %d] = [\n%s\n];\n' % (len(sig), arr)
    )
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    open(out, 'w', encoding='utf-8', newline='\n').write(rs)
    print('[catalog-sign] signed %d bytes -> %s' % (len(data), os.path.basename(out)), file=sys.stderr)
    return 0


if __name__ == '__main__':
    sys.exit(main())
