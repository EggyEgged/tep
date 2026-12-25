/* QEMU virt, direct M-mode entry with no firmware. */
MEMORY { RAM (rwx) : ORIGIN = 0x80000000, LENGTH = 128M }
SECTIONS {
    .text : { *(.startup) *(.text .text.*) } > RAM
    .rodata : { *(.rodata .rodata.* .srodata*) } > RAM
    .data : { *(.data .data.* .sdata*) } > RAM
    .bss (NOLOAD) : { *(.bss .bss.* .sbss*) } > RAM
    stack_top = ORIGIN(RAM) + LENGTH(RAM);
    ASSERT(. <= stack_top - 16K, "insufficient stack memory")
    /DISCARD/ : { *(.eh_frame*) *(.comment) }
}
