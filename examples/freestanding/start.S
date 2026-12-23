# Linux x86-64 entry and abort service. The kernel supplies the initial stack.
.text
.globl _start
_start:
    andq $-16, %rsp
    call tep_trace
    xorl %edi, %edi
    cmpl $58, %eax
    setne %dil
    jmp .Lexit

.globl tep_rt_panic
tep_rt_panic:
    movl $2, %edi
.Lexit:
    movl $60, %eax
    syscall
    ud2
.section .note.GNU-stack,"",@progbits
