# 构建 / 运行 / 测试速查

## 宿主环境（唯一集中写宿主路径的地方）

- 原始工作机：工作目录 `M:\WFOS`；仓库 `M:\WFOS\wfos-repo`；QEMU `C:\Program Files\qemu`；Rust 工具链 `C:\Users\Administrator\.cargo\bin`；Git Bash 用于构建。
- 可移植方式：`QEMU` 指向 `qemu-system-x86_64`，`OVMF_CODE`/`OVMF_VARS` 指向 OVMF 固件；其余用相对路径。
- 宿主依赖：bash、nasm ≥2、python3（Pillow、pycdlib）、rustup nightly + rust-src + llvm-tools-preview；首次生成字库需要 wqy-zenhei/DejaVu（或预先准备 `kernel/src/font.rs`）。
- 运行：QEMU 11.1.0（本机实测），OVMF 用 `edk2-x86_64-code.fd` + `edk2-i386-vars.fd`。

## 构建

```bash
cd src
bash build.sh        # 产物在 src/build/out：wfos-x64.iso、kernel.bin、ramdisk.wfs、image.sig、BOOTX64.EFI 等
```

只走 `bash build.sh`。构建时会：
- 用 owner 私钥签 `drivers/builtin.txt`、`store/catalog.txt`、`image.sig`（kernel+ramdisk）。
- 若找不到 owner 私钥，回退 `tools/dev-signing-key.json` 并警告；生产内核会拒绝该签名产物。
- owner 私钥位置（仓库外，**不在 handoff**）：`M:\WFOS\owner-keys\wfos-release-key.json`；公钥见 `src/kernel/src/wfa_key.rs`。

## 运行/看桌面

```bash
bash tests/run_qemu_seabios.sh   # SeaBIOS 启动 dist/wfos-x64.iso
bash tests/run_qemu_ovmf.sh      # OVMF 启动（需 OVMF_CODE/OVMF_VARS）
```

脚本参数：`QEMU`、`DIST_ISO`、`OUT_DIR`。日志/帧在 `tests/out/`。

## 复现关键实测（手工 QEMU）

```bash
# BIOS + IDE 配置盘 + e1000 + USB UHCI 默认 hub 拓扑
qemu-system-x86_64 -m 512 -cdrom dist/wfos-x64.iso -boot d -display none -vga std \
  -drive file=cfg.img,format=raw,if=ide,index=0,media=disk \
  -device piix3-usb-uhci,id=uhci -device usb-kbd,id=kbd -device usb-mouse,id=ms \
  -netdev user,id=n0 -device e1000,netdev=n0 \
  -vnc 127.0.0.1:1 -gdb tcp::1235 -qmp tcp:127.0.0.1:4470,server=on,wait=off -serial file:serial.log
# 启动后：QMP key esc、key 2 进入桌面；自动化见 docs/自动化测试通道.md
```

NVMe 配置盘：`-machine q35 -drive file=cfg_nvme.img,format=raw,if=none,id=nvm -device nvme,serial=WFOSNVME,drive=nvm`（1MB 配置盘）。
UEFI：`-machine q35 -drive if=pflash,format=raw,unit=0,file=$OVMF_CODE,readonly=on -drive if=pflash,format=raw,unit=1,file=OVMF_VARS -cdrom dist/wfos-x64.iso -boot d`。

Intel HDA 音频（启动三音提示音，WAV 后端录制）：

```bash
qemu-system-x86_64 -m 512 -cdrom dist/wfos-x64.iso -boot d -display none -vga std \
  -audiodev wav,id=snd0,path=hda-out.wav \
  -device intel-hda,id=hda -device hda-output,audiodev=snd0,bus=hda.0 \
  -qmp tcp:127.0.0.1:4470,server=on,wait=off -serial file:serial.log
```

端口/视图：`-vnc 127.0.0.1:1`（VNC 端口 5901），串口 `[hda] chime started (48k/16/s2, tag=1)`、`[hda] ready=1`、`[drv] bound=N pci=M`（含 HDA 时 +1）。QEMU WAV 文件头 data 长度为 0，需按 offset 44 取 PCM 分析；实测仅 QEMU 11.1.0 的 `hda-output` codec（`1af4:0012`），真实 codec 会因拓扑检查跳过。

## 自动化/测试工具

```bash
python3 tools/wfos_auto.py --port 4470 shot out.png     # QMP 截图
python3 tools/wfos_auto.py --port 4470 key meta_l       # QMP 按键
python3 tools/wfos_auto.py --port 4470 move 200 100     # QMP 相对移动（鼠标）
python3 tools/qemu_abs.py --port 1235 down 56 56        # gdbstub 绝对坐标邮箱（QEMU 需 -gdb tcp::1235）
python3 tools/vnc_input.py 127.0.0.1 5901 - shot out.png
python3 tools/mkwwfa.py build src/packages/文凡聊天 -o out.wfa --sign --verify
```

完整测试通道见 `docs/自动化测试通道.md`、`docs/wfa-spec.md`、`docs/2.2-交付与边界.md`。
