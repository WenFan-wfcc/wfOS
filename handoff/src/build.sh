#!/usr/bin/env bash
# wfOS x64 构建脚本 —— 版权所有 (c) 2026 WenFan_wfcc
set -e
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
ROOT="$PWD"
ROOT_WIN=$(cygpath -m "$ROOT" 2>/dev/null || echo "$ROOT")
TARGET="$ROOT/targets/x86_64-wfos.json"
OUT="$ROOT/build/out"
mkdir -p "$OUT"
CFGFLAGS=""
if [ -n "${WFOS_REQUIRE_UEFI:-}" ]; then CFGFLAGS="--cfg wfos_require_uefi"; fi

if [ ! -f kernel/src/font.rs ]; then
  echo "== 生成字形表 ==" >&2
  python3 tools/genfont64.py kernel/src/font.rs kernel/src/font_tail.rs
fi

TOOLBIN=$(ls -d "$HOME"/.rustup/toolchains/nightly-*/lib/rustlib/x86_64-unknown-linux-gnu/bin 2>/dev/null | head -1)
if [ -n "$TOOLBIN" ] && [ -x "$TOOLBIN/llvm-objcopy" ]; then
  OBJCOPY="$TOOLBIN/llvm-objcopy"
else
  TOOLBIN=$(ls -d "$HOME"/.rustup/toolchains/nightly-*/lib/rustlib/x86_64-pc-windows-gnu/bin 2>/dev/null | head -1)
  OBJCOPY="$TOOLBIN/llvm-objcopy.exe"
fi
[ -x "$OBJCOPY" ] || { echo "llvm-objcopy 未找到"; exit 1; }

if [ -f drivers/builtin.txt ]; then
  python3 tools/sign_driver_manifest.py drivers/builtin.txt kernel/src/driver_manifest.rs >&2
fi
if [ -f store/catalog.txt ]; then
  python3 tools/sign_store_catalog.py store/catalog.txt kernel/src/store_catalog.rs >&2
fi

build_crate() { # $1 目录  $2 链接脚本  $3 ELF 名  [$4 target json]
  local tj=${4:-$TARGET}
  echo "== 构建 $1 ==" >&2
  if [ -z "$WFOS_BUILD_STD" ] && rustup target list --installed 2>/dev/null | grep -qx x86_64-unknown-none; then
    local cm=""
    case "$1" in user/*) cm="-C code-model=large" ;; esac
    ( cd "$1" &&
      RUSTFLAGS="-C link-arg=-T$ROOT_WIN/$2 -C link-arg=--gc-sections -C relocation-model=static $cm -A x86_softfloat_sse $CFGFLAGS" \
      cargo +nightly build --release --target x86_64-unknown-none -q ) || { echo "构建失败: $1" >&2; exit 1; }
  else
    ( cd "$1" &&
      RUSTFLAGS="-C link-arg=-T$ROOT_WIN/$2 -C link-arg=--gc-sections -C relocation-model=static -A x86_softfloat_sse $CFGFLAGS" \
      cargo +nightly build -Zjson-target-spec -Z build-std=core \
        -Z build-std-features=compiler-builtins-mem \
        --release --target "$tj" -q ) || { echo "构建失败: $1" >&2; exit 1; }
  fi
  find "$1/target" -path "*/release/*" -maxdepth 3 -name "$3" -type f | head -1
}

for c in hello pehost attack; do
  elf=$(build_crate "user/$c" user/user.ld "$c"64 "$ROOT/targets/x86_64-wfos-user.json")
  "$OBJCOPY" -O binary "$elf" "$OUT/$c.code"
  python3 tools/mkwfx64.py "$elf" "$OUT/$c.code" "$OUT/$c.wfx" >&2
  rm -f "$OUT/$c.code"
done

mkdir -p kernel/res
nasm -f bin -o "$OUT/mbr.bin" boot/src/mbr.asm
nasm -f bin -o "$OUT/mbrh.bin" boot/src/mbrh.asm
nasm -f bin -o "$OUT/stage2.bin" boot/src/stage2.asm
cp "$OUT/mbrh.bin" "$OUT/stage2.bin" kernel/res/

elf=$(build_crate kernel kernel/kernel.ld wfos-kernel64)
"$OBJCOPY" -O binary "$elf" "$OUT/kernel.bin"
echo "  -> kernel.bin ($(stat -c%s "$OUT/kernel.bin") 字节)" >&2

nasm -f bin -o "$OUT/d64.bin" demo/demo64.asm
nasm -f bin -o "$OUT/d32.bin" demo/demo32.asm
python3 tools/mkpe.py 64 "$OUT/d64.bin" "$OUT/demo.exe" >&2
python3 tools/mkpe.py 32 "$OUT/d32.bin" "$OUT/demo32.exe" >&2
printf 'wfOS x64\n兼容层演示：demo.exe 为 PE32+，demo32.exe 为 PE32，两者均真实运行\n' > "$OUT/readme-x64.txt"

echo "== 打包 WFA 应用包 ==" >&2
SIGN_KEY="${WFOS_SIGNING_KEY:-}"
if [ -z "$SIGN_KEY" ] && [ -f "$ROOT/../owner-keys/wfos-release-key.json" ]; then SIGN_KEY="$ROOT/../owner-keys/wfos-release-key.json"; fi
if [ -z "$SIGN_KEY" ] && [ -f "$ROOT/owner-keys/wfos-release-key.json" ]; then SIGN_KEY="$ROOT/owner-keys/wfos-release-key.json"; fi
if [ -z "$SIGN_KEY" ]; then
  SIGN_KEY="$ROOT/tools/dev-signing-key.json"
  echo "警告：未找到 owner-keys/wfos-release-key.json，使用开发密钥签名；内核只信主人发布密钥，此包不会被生产内核接受" >&2
fi
python3 tools/mkwwfa.py build "packages/文凡聊天" -o "$OUT/文凡聊天-1.0.0.wfa" --key "$SIGN_KEY" --sign --verify >&2

RAM_FILES=(
  "hello.wfx=$OUT/hello.wfx" "pehost.wfx=$OUT/pehost.wfx" "attack.wfx=$OUT/attack.wfx"
  "demo.exe=$OUT/demo.exe" "demo32.exe=$OUT/demo32.exe"
  "readme.txt=$OUT/readme-x64.txt"
  "font.ttf=build/assets/font.ttf"
  "cloud.cfg=build/assets/cloud.cfg"
)
# 测试用：WFOS_NO_CHAT_PKG=1 时不在 ramdisk 放聊天 WFA，用配置盘里的持久化包体走恢复路径
if [ -z "${WFOS_NO_CHAT_PKG:-}" ]; then
  RAM_FILES+=("文凡聊天-1.0.0.wfa=$OUT/文凡聊天-1.0.0.wfa")
fi
if [ -n "${WFOS_EXTRA_RAM:-}" ]; then
  RAM_FILES=("$WFOS_EXTRA_RAM" "${RAM_FILES[@]}")
fi
python3 tools/mkwfs64.py "$OUT/ramdisk.wfs" "${WFOS_RAM_BLOCKS:-128}" "${RAM_FILES[@]}"

# 系统镜像签名清单：UEFI 引导器启动时用 owner 公钥验签并比对外核/内存盘 SHA-256
python3 tools/sign_image_manifest.py "$OUT/kernel.bin" "$OUT/ramdisk.wfs" "$OUT/image.sig" >&2

if [ -f boot/uefi/Cargo.toml ]; then
  echo "  -> 构建 UEFI 引导器" >&2
  rustup target list --installed 2>/dev/null | grep -q x86_64-unknown-uefi || rustup target add x86_64-unknown-uefi >/dev/null 2>&1
  ( cd boot/uefi && cargo build --release >/dev/null 2>&1 ) || { echo "UEFI 引导器构建失败"; exit 1; }
  cp boot/uefi/target/x86_64-unknown-uefi/release/wfos-uefi.efi "$OUT/BOOTX64.EFI"
fi
python3 tools/mkfat.py
python3 tools/mkimg64.py
echo "== 完成 ==" >&2
ls -l "$OUT"/*.img "$OUT"/*.iso
