# 云端冒烟实测（2027-01-02，本轮接管）

## 环境
- Debian 12, QEMU 7.2.22, OVMF `/usr/share/OVMF/OVMF_CODE_4M.fd`+`OVMF_VARS_4M.fd`
- ISO: `build/out/wfos-x64.iso` sha256 `3ae9cc3f7ba350a9b75cfde83344902a05b467118f6bfc2e32b61abc561e7cdf`（owner 签名构建产物，kernel 196eb644ac1dd254）

## 命令
- BIOS：`qemu-system-x86_64 -machine q35 -m 128 -cdrom build/out/wfos-x64.iso -boot d -display none -vnc 127.0.0.1:1 -qmp tcp:127.0.0.1:4470,server=on,wait=off -serial file:/root/wfos-smoke-bios.serial -monitor none -no-reboot -net none -device ich9-intel-hda -device hda-output -device qemu-xhci,id=xhci -device usb-kbd -device usb-mouse`
- UEFI：同上加 OVMF pflash，VNC :2 / QMP 4471，无 USB 设备。
- 截图：`python3 tools/wfos_auto.py --port <qmp> shot <file.ppm>`（PIL 转 PNG）

## 结果（PASS）
- BIOS 串口：`[wfa] 3 PASS / 0 FAIL`、`[drv] builtin=8 planned=2 owner_sig=1`、`[boot] uefi_verified=0`、`[acpi] tables=5 ... mcfg=1`、`[hda] ready=1`、`[drv] bound=1 pci=7`，进入 desktop。截图 `bios-desktop.png`、`bios-mouse-moved.png`。
- UEFI 串口：`[uefi] image signature OK owner=1 ...`、`[boot] uefi_verified=1`、`[wfa] 3 PASS / 0 FAIL`、`[drv] builtin=8 planned=2 owner_sig=1`、`[hda] ready=1`，进入 desktop。截图 `uefi-desktop.png`。

## 边界
- 云端 QEMU 7.2.22（非本地 11.1.0）；仅冒烟未做全功能回归（WFA 持久化/NVMe/UEFI 篡改拒绝等沿用既有证据）。
- xHCI 设备已附加但本轮未验证 USB 输入；HDA 仅确认 ready/chime 序列。
