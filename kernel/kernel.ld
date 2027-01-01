/* wfOS x64 内核链接脚本 —— 版权所有 (c) 2026 WenFan_wfcc */
ENTRY(_start)
SECTIONS
{
  . = 0x100000;
  .text : {
    KEEP(*(.text.entry))
    *(.text .text.*)
  }
  .rodata : ALIGN(16) { *(.rodata .rodata.*) }
  .data : ALIGN(16) { *(.data .data.*) }
  .bss : ALIGN(4096) {
    __bss_start = .;
    *(.bss .bss.*)
    *(COMMON)
    . = ALIGN(16);
    __bss_end = .;
  }
  . = ALIGN(4096);
  __kernel_end = .;
  .bigbss 0xE00000 (NOLOAD) : {
    *(.bigbss)
  }
  /DISCARD/ : { *(.comment) *(.note*) *(.eh_frame*) *(.llvm*) }
}
