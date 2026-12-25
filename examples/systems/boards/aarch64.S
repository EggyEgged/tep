// QEMU virt with secure and virtualization extensions off starts at EL1.
.section .startup,"ax"
.globl reset
reset:
    msr daifset, #15
    msr spsel, #1
    ldr x0, =stack_top
    mov sp, x0
    mov x0, #(3 << 20)
    msr cpacr_el1, x0
    adr x0, vectors
    msr vbar_el1, x0
    isb
    bl board_main
unexpected:
    b unexpected

// Only pulse() may issue SVC. It is a C call, so the C callback may
// clobber caller-saved registers. Save the link register across the BL.
.section .vectors,"ax"
.balign 2048
vectors:
.rept 4
    b unexpected
    .balign 128
.endr
    mrs x0, esr_el1
    lsr x0, x0, #26
    cmp x0, #0x15          // SVC from AArch64 at this EL using SP_EL1
    b.ne unexpected
    str x30, [sp, #-16]!
    bl pulse_handler
    ldr x30, [sp], #16
    eret
    .balign 128
.rept 11
    b unexpected
    .balign 128
.endr

.text
.globl pulse
pulse:
    svc #0
    ret

.globl counter
counter:
    adr x0, events
    ret

.bss
.balign 4
events: .space 4
