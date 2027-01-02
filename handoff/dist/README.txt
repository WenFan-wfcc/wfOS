wfOS 2.2 开发线 · 最终 ISO
文件：wfos-x64.iso
大小：2,797,568 字节
sha256：0582aff42c4857de6c0aae9644cb4d38cdda2617c56236ef706e7c6f42a01ec7
对应源码：GitHub WenFan-wfcc/wfOS main af3a154
签名：
  - 内核/内存盘由 image.sig 清单签名，UEFI 引导器启动时用 owner 公钥验签（通过则内核日志 [boot] uefi_verified=1）。
  - WFA、驱动清单、商店目录均由 owner 私钥签名。
  - BIOS 路径未验签（[boot] uefi_verified=0）。
边界：
  - 官网软件（微信/QQ/WPS/钉钉/抖音）仅登记官方来源，未适配、当前不能运行。
  - HDA/WiFi/GPU 未接入；USB 仅 UHCI（无 EHCI/xHCI）。
  - 完整说明见 ../docs/2.2-交付与边界.md。
构建：cd ../src && bash build.sh（需要 owner 私钥才能产生生产签名；见 ../04-BUILD.md）。
