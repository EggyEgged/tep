# GRUB supplies flat segments and clears the ELF BSS. Identity map the
# first 2 MiB (VGA + kernel) on a single QEMU x86-64 CPU.
.section .multiboot,"a"
.balign 4
.long 0x1badb002, 3, -(0x1badb002 + 3)

.section .startup,"ax"
.code32
.globl boot32
boot32:
    cli
    cld
    cmp $0x2badb002, %eax
    jne halt
    movl $(pdpt + 3), pml4
    movl $(pd + 3), pdpt
    movl $0x83, pd
    mov $pml4, %eax
    mov %eax, %cr3
    mov %cr4, %eax
    or $0x620, %eax            # PAE, OSFXSR, OSXMMEXCPT
    mov %eax, %cr4
    mov $0xc0000080, %ecx
    rdmsr
    or $0x100, %eax            # EFER.LME
    wrmsr
    mov %cr0, %eax
    and $~12, %eax
    or $0x80000002, %eax       # paging, monitor coprocessor
    mov %eax, %cr0
    lgdt gdtr
    ljmp $8, $long_mode

.code64
long_mode:
    mov $16, %eax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %ss
    mov $stack_end, %rsp

    # Install a 64-bit interrupt gate only for the unmasked PIT IRQ.
    mov $pit_handler, %eax
    mov %ax, idt + 512
    movw $8, idt + 514
    movb $0x8e, idt + 517
    shr $16, %eax
    mov %ax, idt + 518
    lidt idtr
    call kernel_main
halt:
    cli
    hlt
    jmp halt

.globl tick_address
tick_address:
    lea ticks(%rip), %rax
    ret

.balign 8
gdt:
    .quad 0, 0x00af9a000000ffff, 0x00cf92000000ffff
gdtr:
    .word 23
    .long gdt
idtr:
    .word 4095
    .quad idt
.bss
.balign 4096
pml4: .skip 4096
pdpt: .skip 4096
pd: .skip 4096
idt: .skip 4096
ticks: .skip 8
.balign 16
stack: .skip 65536
stack_end:

.text
.globl cursor_address
cursor_address:
    lea cursor(%rip), %rax
    ret
.globl frame_address
frame_address:
    shl $12, %rdi
    lea pages(%rdi), %rax
    ret
.bss
cursor: .skip 8
.balign 4096
pages: .skip 16384
