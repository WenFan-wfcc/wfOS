wfOS x64 2.2 最终镜像（HDA 版）

文件：wfos-x64.iso
大小：2,799,616 B
sha256：c50b5f4a0e7ff824c26ddb7ed859ba8fdb5f5ac0a313faeaca31a79bcb12f5d5
kernel.bin：576,304 B
对应源码：GitHub WenFan-wfcc/wfOS main 1cd54c4
启动：BIOS（SeaBIOS）或 UEFI（OVMF）+ q35；QEMU 11.1.0 实测。

签名：
  - 内核/内存盘由 image.sig 清单签名，UEFI 引导器启动时用 owner 公钥验签（通过则内核日志 [boot] uefi_verified=1）。
  - WFA、驱动清单、商店目录均由 owner 私钥签名。
  - BIOS 路径未验签（[boot] uefi_verified=0）。

本版新增：
  - Intel HDA 音频驱动（CORB/RIRB + BDL DMA），启动播放 0.6s 三音提示音（660/880/1320 Hz）；
    QEMU 用 -audiodev wav + -device intel-hda + -device hda-output 录制验证，WAV 非静音。
  - 驱动清单内置 8 项 / 规划 2 项（WiFi、GPU）。

边界：
  - 官网软件（微信/QQ/WPS/钉钉/抖音）仅登记官方来源，未适配、当前不能运行。
  - 完整驱动框架、xHCI/EHCI、WiFi/GPU、WFS 可写、BIOS 路径验签仍未完成。
  - HDA 仅支持 QEMU hda-output codec 拓扑；固定 48k/16-bit/立体声单次提示音，无通用 PCM 播放/录音/音量/中断接口。
  - 完整说明见 ../docs/2.2-交付与边界.md；检查清单见 ../CHECKLIST.md。
