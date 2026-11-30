; apps/nf_editor.asm — example .nf userspace text editor app.
; Assembles with: nasm -f bin nf_editor.asm -o nf_editor.bin
; Entry: jump here; rsp already set by kernel to 0x30001000.

[bits 64]
[org 0x30000000]

section .text
global _start
_start:
    ; print welcome message
    mov ebx, msg_welcome
    mov eax, 1          ; sys_put_str
    int 0x80

    ; print prompt
    mov ebx, msg_prompt
    mov eax, 1
    int 0x80

    ; exit
    mov eax, 4          ; sys_exit
    int 0x80
.halt:
    hlt
    jmp .halt

section .data
msg_welcome: db "retro_os .nf text editor (nf_editor)", 13, 10, 0
msg_prompt:  db "Type text (not implemented in v1.0). Press any key to exit.", 13, 10, 0
