#!/usr/bin/env bash
set -u
cd "$(dirname "$0")/.."
ROOT="$PWD"; OUT="${OUT_DIR:-$ROOT/tests/out}"; mkdir -p "$OUT"
ISO="${DIST_ISO:-$ROOT/dist/wfos-x64.iso}"
QEMU_BIN="${QEMU:-$(command -v qemu-system-x86_64 2>/dev/null || true)}"
OVMF="${OVMF_CODE:-}"
for f in /usr/share/OVMF/OVMF_CODE.fd /usr/share/edk2/ovmf/OVMF_CODE.fd "/c/Program Files/qemu/share/edk2-x86_64-code.fd"; do [ -z "$OVMF" ] && [ -f "$f" ] && OVMF="$f"; done
VARS="${OVMF_VARS:-}"
for f in /usr/share/OVMF/OVMF_VARS.fd /usr/share/edk2/ovmf/OVMF_VARS.fd "/c/Program Files/qemu/share/edk2-i386-vars.fd"; do [ -z "$VARS" ] && [ -f "$f" ] && VARS="$f"; done
[ -x "$QEMU_BIN" ] && [ -f "$OVMF" ] && [ -f "$VARS" ] || { echo "需要 QEMU + OVMF_CODE + OVMF_VARS（可用环境变量指定）"; exit 2; }
cp "$VARS" "$OUT/ovmf-vars.fd"
LOG="$OUT/qemu-ovmf-serial.log"; SHOT="$OUT/qemu-ovmf.ppm"; rm -f "$LOG" "$SHOT"
"$QEMU_BIN" -m 1024 -drive if=pflash,format=raw,unit=0,readonly=on,file="$OVMF" \
  -drive if=pflash,format=raw,unit=1,file="$OUT/ovmf-vars.fd" -cdrom "$ISO" -boot d -display none -vga std \
  -qmp tcp:127.0.0.1:4456,server=on,wait=off -serial file:"$LOG" >/dev/null 2>&1 &
QPID=$!; trap 'kill $QPID 2>/dev/null || true' EXIT
for i in $(seq 1 60); do [ -s "$LOG" ] && grep -q '\[kernel\] desktop' "$LOG" && break; sleep 1; done
sleep 2
python3 "$ROOT/tools/wfos_auto.py" --port 4456 shot "$SHOT" >/dev/null 2>&1 || true
kill $QPID 2>/dev/null || true; wait $QPID 2>/dev/null || true
echo "串口日志: $LOG"; echo "截图: $SHOT"
if grep -q '\[kernel\] desktop' "$LOG"; then echo "PASS: OVMF 已进入桌面"; else echo "FAIL: OVMF 未进入桌面"; exit 1; fi
