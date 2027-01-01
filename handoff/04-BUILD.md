# 构建/运行/测试速查

## 宿主环境（唯一集中写宿主路径的地方）

- 原始工作机工作目录：`M:\WFOS`；仓库：`M:\WFOS\wfos-repo`；旧交付目录：`M:\WFOS\文凡OS-2.1.0`；QEMU 安装：`C:\Program Files\qemu`；VMware Workstation：`C:\Program Files (x86)\VMware\VMware Workstation`；Rust 工具链：`C:\Users\Administrator\.cargo\bin`。
- 可移植方式：设置环境变量 `QEMU` 指向 qemu-system-x86_64，`VMRUN` 指向 vmrun；其余脚本均用本目录相对路径。
- 构建需要：Linux x86-64（推荐 WSL/Linux）或 Windows Git Bash；rustup nightly + rust-src + llvm-tools-preview；nasm ≥2；python3（Pillow、pycdlib）；首次生成字库需要文泉驿正黑与 DejaVu 字体（或预先准备 `kernel/src/font.rs`）。
- 运行需要：QEMU（含 share/edk2-x86_64-code.fd 与 edk2-i386-vars.fd）或 VMware Workstation（BIOS/UEFI）。QEMU 在 Linux 包名通常为 `qemu-system-x86 ovmf`。

## 构建

```bash
cd src
bash build.sh          # 产物在 src/build/out：wfos-x64.iso、kernel.bin、ramdisk.wfs、BOOTX64.EFI 等
```

只走 `bash build.sh`。首次缺 `kernel/src/font.rs` 会自动生成字体表；Windows Git Bash 需要让 `python3` 指向真实 Python 并准备 pycdlib/Pillow。

## 运行/看桌面

```bash
# QEMU SeaBIOS（handoff 根目录，脚本自动找 QEMU）
bash tests/run_qemu_seabios.sh
# QEMU OVMF
bash tests/run_qemu_ovmf.sh
```

脚本参数可用环境变量 `QEMU`、`DIST_ISO`、`OUT_DIR` 覆盖。日志/帧在 `tests/out/`。

## 自动化/测试工具

```bash
python3 tools/wfos_auto.py --port 4444 shot out.png     # QMP 截图
python3 tools/qemu_abs.py --port 1235 down 56 56        # 绝对坐标邮箱（QEMU 需 -gdb tcp::1235）
python3 tools/vnc_input.py 127.0.0.1 5901 - shot out.png
python3 tools/mkwwfa.py build src/packages/文凡聊天 -o out.wfa --sign --verify
```

完整说明见 `docs/自动化测试通道.md`、`docs/wfa-spec.md`。

## 后台

```bash
CF_API_TOKEN=<从用户处获取，不写文件> CF_ACCOUNT_ID=0fce916424fbee11649d83c8f175c055 node tools/deploy_os_worker.mjs
WFOS_ADMIN_PW=<向用户索取> node tools/verify_os_worker.mjs
```
