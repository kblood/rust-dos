/* Layout of a DOS program: three plain sections, because that is all the go32 stub loads.
   Page 0 is left out for null pointers. The stack comes first, so that one that grows too far meets page 0 and the
   end of our memory instead of our data. Another size: `-C link-arg=--defsym=__stack_size=0x40000`. */
OUTPUT_FORMAT(elf32-i386)
ENTRY(_start)
PROVIDE(__stack_size = 0x100000);

PHDRS { text PT_LOAD FLAGS(5); data PT_LOAD FLAGS(6); }

SECTIONS
{
  __stack_bottom = 0x1000;
  __stack_top = ALIGN(__stack_bottom + __stack_size, 0x1000);
  . = __stack_top;
  .text : ALIGN(16) {
    __image_start = .;
    KEEP(*(.text.start))
    *(.text .text.*)
    __text_end = .;
    . = ALIGN(16);
    *(.rodata .rodata.*)
    *(.eh_frame .eh_frame.* .gcc_except_table .gcc_except_table.*)
  } :text
  .data : ALIGN(0x1000) {
    *(.data .data.* .got .got.plt)
    . = ALIGN(16);
    __init_array_start = .;
    KEEP(*(SORT_BY_INIT_PRIORITY(.init_array.*)))
    KEEP(*(.init_array))
    __init_array_end = .;
    . = ALIGN(16);
  } :data
  .bss : ALIGN(16) {
    __bss_start = .;
    *(.bss .bss.* COMMON)
    . = ALIGN(16);
  } :data
  __image_end = .;
  /DISCARD/ : { *(.comment) *(.note .note.*) }
}
