.section .startup,"ax"
.globl reset
reset:
    la sp, stack_top
    la t0, vector
    csrw mtvec, t0
    li t0, 8
    csrw mie, t0              // machine software interrupts only
    csrs mstatus, t0
    call board_main
unexpected:
    j unexpected

.balign 4
vector:
    csrw mscratch, t0
    csrr t0, mcause
    bgez t0, unexpected
    slli t0, t0, 1
    addi t0, t0, -6          // cause 3, machine software interrupt
    bnez t0, unexpected
    csrr t0, mscratch
    j pulse_handler           // wrapper preserves interrupted registers

.text
.globl pulse
pulse:
    li t0, 0x02000000        // CLINT MSIP for hart 0
    li t1, 1
    sw t1, 0(t0)
    fence iorw, iorw
    ret

.globl counter
counter:
    la a0, events
    ret

.bss
.balign 4
events: .space 4
