.syntax unified
.thumb
.section .vectors,"a",%progbits
.word stack_top
.word reset
.rept 12
.word unexpected
.endr
.word pulse_handler      // PendSV is exception number 14
.word unexpected

.text
.globl reset
.thumb_func
reset:
    bl board_main
.thumb_func
unexpected:
    b unexpected

.globl pulse
.thumb_func
pulse:
    ldr r0, =0xe000ed04  // ICSR.PENDSVSET
    mov r1, #0x10000000
    str r1, [r0]
    dsb
    isb
    bx lr

.globl counter
.thumb_func
counter:
    ldr r0, =events
    bx lr

.bss
.balign 4
events: .space 4
