OUTPUT_FORMAT(elf64-x86-64)
SECTIONS {
    . = 1M;
    .multiboot : { KEEP(*(.multiboot)) }
    .boot ALIGN(4096) : { *(.startup) *(.kernel.start) }
    .text ALIGN(4096) : { *(.text .text.*) }
    .rodata ALIGN(4096) : { *(.rodata .rodata.*) }
    .data ALIGN(4096) : { *(.data .data.*) }
    .bss ALIGN(4096) (NOLOAD) : { *(.bss .bss.*) }
    ASSERT(. < 2M, "kernel exceeds startup identity map")
    /DISCARD/ : { *(.eh_frame*) *(.comment) }
}
