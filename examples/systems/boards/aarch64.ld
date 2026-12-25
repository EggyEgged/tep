/* QEMU virt, 128 MiB RAM. Leave room at the base for boot data. */
MEMORY { RAM (rwx) : ORIGIN = 0x40080000, LENGTH = 127M }
SECTIONS {
    .text : { *(.startup) KEEP(*(.vectors)) *(.text .text.*) } > RAM
    .rodata : { *(.rodata .rodata.*) } > RAM
    .data : { *(.data .data.*) } > RAM
    .bss (NOLOAD) : { *(.bss .bss.*) } > RAM
    stack_top = ORIGIN(RAM) + LENGTH(RAM);
    ASSERT(. <= stack_top - 16K, "insufficient stack memory")
    /DISCARD/ : { *(.eh_frame*) *(.comment) }
}
