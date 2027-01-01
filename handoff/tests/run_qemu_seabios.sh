#!/usr/bin/env bash
set -u
cd "$(dirname "$0")/.."
ROOT="$PWD"; OUT="${OUT_DIR:-$ROOT/tests/out}"; mkdir -p "$OUT"
ISO="${DIST_ISO:-$ROOT/dist/wfos-x64.iso}"
QEMU_BIN="${QEMU:-$(command -v qemu-system-x86_64 2>/dev/null || true)}"
[ -z "$QEMU_BIN" ] && [ -x "/c/Program Files/qemu/qemu-system-x86_64.exe" ] && QEMU_BIN="/c/Program Files/qemu/qemu-system-x86_64.exe"
[ -x "$QEMU_BIN" ] || { echo "找不到 QEMU，请设置 QEMU=/path/qemu-system-x86_64"; exit 2; }
[ -f "$ISO" ] || { echo "缺少 $ISO"; exit 2; }
LOG="$OUT/qemu-seabios-serial.log"; SHOT="$OUT/qemu-seabios.ppm"; rm -f "$LOG" "$SHOT"
"$QEMU_BIN" -m 1024 -cdrom "$ISO" -boot d -display none -vga std \
  -qmp tcp:127.0.0.1:4455,server=on,wait=off -serial file:"$LOG" >/dev/null 2>&1 &
QPID=$!
trap 'kill $QPID 2>/dev/null || true' EXIT
for i in $(seq 1 40); do [ -s "$LOG" ] && grep -q '\[kernel\] desktop' "$LOG" && break; sleep 1; done
sleep 2
python3 "$ROOT/tools/wfos_auto.py" --port 4455 shot "$SHOT" >/dev/null 2>&1 || true
kill $QPID 2>/dev/null || true; wait $QPID 2>/dev/null || true
echo "串口日志: $LOG"; echo "截图: $SHOT"
if grep -q '\[kernel\] desktop' "$LOG"; then echo "PASS: 已进入桌面"; else echo "FAIL: 未检测到 [kernel] desktop"; exit 1; fi
