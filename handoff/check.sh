#!/usr/bin/env bash
# 交接包三问自检：能不能构建 / 能不能跑 / 镜像和发布件是不是同一版
set -u
cd "$(dirname "$0")"
ROOT="$PWD"
ok=0
say(){ printf '%s\n' "$*"; }

say "== 1. 构建能力 (BUILD) =="
build_ok=1
for c in bash nasm python3; do
  if command -v "$c" >/dev/null 2>&1; then say "  OK  $c: $(command -v "$c")"; else say "  MISS $c"; build_ok=0; fi
done
if command -v rustup >/dev/null 2>&1; then say "  OK  rustup: $(rustup --version 2>/dev/null | head -1)"; else say "  MISS rustup"; build_ok=0; fi
if command -v rustup >/dev/null 2>&1; then
  if rustup toolchain list 2>/dev/null | grep -q '^nightly'; then say "  OK  nightly toolchain"; else say "  MISS nightly toolchain (rustup toolchain install nightly --component rust-src,llvm-tools-preview)"; build_ok=0; fi
fi
if python3 -c 'import PIL,pycdlib' >/dev/null 2>&1; then say "  OK  python3 Pillow+pycdlib"; else say "  MISS python3 Pillow/pycdlib (pip install pillow pycdlib)"; build_ok=0; fi
if [ -f src/kernel/src/font.rs ]; then say "  OK  src/kernel/src/font.rs 已存在"; else say "  INFO 首次构建将由 tools/genfont64.py 生成 font.rs（需系统字体 wqy-zenhei + DejaVu）"; fi
if [ "${HANDOFF_FULL_BUILD:-0}" = "1" ]; then
  say "  运行完整构建 bash src/build.sh ..."
  ( cd src && bash build.sh ) && say "  OK  build.sh exit=0" || { say "  FAIL build.sh"; build_ok=0; }
else
  say "  说明：依赖满足即判定“具备构建条件”；设 HANDOFF_FULL_BUILD=1 可实际跑 bash src/build.sh"
fi
[ "$build_ok" = 1 ] && say "BUILD: YES" || say "BUILD: NO"

say "== 2. 运行能力 (RUN) =="
run_ok=0
QEMU_BIN="${QEMU:-$(command -v qemu-system-x86_64 2>/dev/null || true)}"
[ -z "$QEMU_BIN" ] && [ -x "/c/Program Files/qemu/qemu-system-x86_64.exe" ] && QEMU_BIN="/c/Program Files/qemu/qemu-system-x86_64.exe"
if [ -n "$QEMU_BIN" ] && [ -x "$QEMU_BIN" ]; then say "  OK  QEMU: $QEMU_BIN"; run_ok=1; else say "  MISS QEMU (设置 QEMU=/path/qemu-system-x86_64 或安装 QEMU)"; fi
OVMF="${OVMF_CODE:-}"
for f in "$OVMF" "/usr/share/OVMF/OVMF_CODE.fd" "/usr/share/edk2/ovmf/OVMF_CODE.fd" "/c/Program Files/qemu/share/edk2-x86_64-code.fd"; do [ -n "$f" ] && [ -f "$f" ] && { say "  OK  OVMF: $f"; break; }; done
VMRUN="${VMRUN:-$(command -v vmrun 2>/dev/null || true)}"
[ -n "$VMRUN" ] && say "  INFO VMware vmrun: $VMRUN" || say "  INFO 未检测到 vmrun（可选，模板在 vm/）"
[ "$run_ok" = 1 ] && say "RUN: YES (bash tests/run_qemu_seabios.sh)" || say "RUN: NO"

say "== 3. 镜像与发布件同版性 (VERSION) =="
ver_ok=1
if command -v sha256sum >/dev/null 2>&1; then SHACMD="sha256sum"; else SHACMD="shasum -a 256"; fi
if [ -f dist/SHA256SUMS.txt ]; then
  ( cd dist && $SHACMD -c SHA256SUMS.txt ) || ver_ok=0
else
  say "  MISS dist/SHA256SUMS.txt"; ver_ok=0
fi
ISO_SHA="$($SHACMD dist/wfos-x64.iso 2>/dev/null | awk '{print $1}')"
say "  dist/wfos-x64.iso sha256=$ISO_SHA"
if [ -f src/build/out/wfos-x64.iso ]; then
  B_SHA="$($SHACMD src/build/out/wfos-x64.iso 2>/dev/null | awk '{print $1}')"
  say "  src/build/out/wfos-x64.iso sha256=$B_SHA"
  [ "$ISO_SHA" = "$B_SHA" ] && say "  OK  dist ISO 与当前源码构建产物逐字节一致" || { say "  WARN dist ISO 与当前 build/out 不同（源码构建可复现，但当前目录不是同一次构建产物）"; ver_ok=0; }
else
  say "  INFO 当前没有 src/build/out 可对照；以 dist/SHA256SUMS.txt 为准"
fi
[ "$ver_ok" = 1 ] && say "VERSION: MATCH" || say "VERSION: MISMATCH/NOT_BUILT"

say "== 凭据排除检查 =="
if find . -name '账号.txt' | grep -q .; then say "  FAIL 包内发现 账号.txt"; exit 1; else say "  OK  包内无 账号.txt"; fi
say "完成。检查项失败请按上面 MISS/WARN 处理。"
exit $([ "$build_ok" = 1 ] && [ "$run_ok" = 1 ] && [ "$ver_ok" = 1 ] && echo 0 || echo 1)
