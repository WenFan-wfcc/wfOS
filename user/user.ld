/* wfOS x64 用户程序链接脚本 —— 版权所有 (c) 2026 WenFan_wfcc */
ENTRY(_start)
SECTIONS
{
  . = 0x8000000018;
  .text : {
    KEEP(*(.text.entry))
    *(.text .text.*)
  }
  .rodata : ALIGN(16) { *(.rodata .rodata.*) }
  .data : ALIGN(16) { *(.data .data.*) }
  .bss : ALIGN(16) {
    *(.bss .bss.*)
    *(COMMON)
    . = ALIGN(16);
  }
  /DISCARD/ : { *(.comment) *(.note*) *(.eh_frame*) *(.llvm*) }
}
