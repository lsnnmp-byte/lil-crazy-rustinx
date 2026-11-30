; syscall_handler.asm — int 0x80 handler for retro_os.
; Saves all registers, calls syscall_dispatch(rsp), restores, iretq.
;
; Build: nasm -f elf64 syscall_handler.asm -o syscall_handler.o

[bits 64]
section .text

global syscall_handler
extern syscall_dispatch

; Register frame layout on stack after all pushes:
; [rsp+0]  = r15  (last pushed)
; [rsp+8]  = r14
; [rsp+16] = r13
; [rsp+24] = r12
; [rsp+32] = r11
; [rsp+40] = r10
; [rsp+48] = r9
; [rsp+56] = r8
; [rsp+64] = rdi
; [rsp+72] = rsi
; [rsp+80] = rdx
; [rsp+88] = rcx
; [rsp+96] = rbx
; [rsp+104]= rax  (first pushed, contains syscall number)

syscall_handler:
    ; Save all general purpose registers
    push rax
    push rbx
    push rcx
    push rdx
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15

    ; Pass pointer to saved register frame (rsp) in rdi
    mov rdi, rsp
    call syscall_dispatch

    ; syscall_dispatch returns result in rax; save it back to the stack frame
    mov [rsp + 104], rax

    ; Restore all general purpose registers
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rdx
    pop rcx
    pop rbx
    pop rax

    iretq
