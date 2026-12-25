/* MPS2 AN385. Place the boot vectors at the Cortex-M reset address. */
MEMORY {
    CODE (rx) : ORIGIN = 0, LENGTH = 4M
    RAM (rw) : ORIGIN = 0x20000000, LENGTH = 4M
}
SECTIONS {
    .vectors : { KEEP(*(.vectors)) } > CODE
    .text : { *(.text .text.*) } > CODE
    .rodata : { *(.rodata .rodata.*) } > CODE
    .data : { *(.data .data.*) } > RAM
    .bss (NOLOAD) : { *(.bss .bss.*) } > RAM
    stack_top = ORIGIN(RAM) + LENGTH(RAM);
    ASSERT(. <= stack_top - 16K, "insufficient stack memory")
    /DISCARD/ : { *(.ARM.exidx*) *(.eh_frame*) *(.comment) }
}
