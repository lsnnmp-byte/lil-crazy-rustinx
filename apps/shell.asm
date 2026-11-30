; apps/shell.asm — example userspace shell app for retro_os.
; Assembles with: nasm -f bin shell.asm -o shell.bin
; Entry: jump here; rsp already set by kernel to 0x30001000.

[bits 64]
[org 0x30000000]

section .text
global _start
_start:
    ; print "retro_os shell (ruapp)\r\n" via sys_put_str
    mov ebx, msg
    mov eax, 1          ; sys_put_str
    int 0x80

    ; print a prompt
    mov ebx, prompt
    mov eax, 1
    int 0x80

    ; exit
    mov eax, 4          ; sys_exit
    int 0x80
.halt:
    hlt
    jmp .halt

section .data
msg:    db "retro_os userspace shell (.ruapp) loaded OK", 13, 10, 0
prompt: db "> ", 0
