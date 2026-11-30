; boot.asm — from-scratch BIOS bootloader, real -> protected -> long mode.
; No GRUB, no multiboot2, no VESA (uses VGA text mode).
; Stage 1 (512 bytes, 0xAA55):
;   1. Load kernel + RUFS ramdisk from disk sectors (INT 13h) to 0x200000
;   2. Enter protected mode, then long mode
;   3. Jump to kernel _start at 0x200000
;
; Build: nasm -f bin boot.asm -o boot.bin

[bits 16]
[org 0x7C00]

start:
    cli
    xor ax, ax
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov sp, 0x7C00
    sti

    ; announce
    mov si, msg_load
    call print16

    ; ---- load kernel + ramdisk from disk (drive 0x80) to ES:BX = 0x2000:0x0000 ----
    mov ax, 0x2000
    mov es, ax
    xor bx, bx                    ; ES:BX = 0x200000
    mov ah, 0x02                  ; read sectors
    mov al, 128                   ; sectors to read (64 KiB: kernel + ramdisk)
    mov ch, 0                     ; cylinder 0
    mov cl, 2                     ; start sector 2
    mov dh, 0                     ; head 0
    mov dl, 0x80                  ; drive 0x80
    int 0x13
    jc disk_error

    ; ---- load GDT (64-bit) ----
    lgdt [gdt64.ptr]

    ; enable protected mode
    mov eax, cr0
    or eax, 1
    mov cr0, eax

    ; far jump into 64-bit code segment
    jmp 0x08:long_mode

[bits 64]
long_mode:
    ; set up data segments
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax

    ; set a stack above the kernel load area
    mov rsp, 0x200000 + 32 * 1024  ; stack right after loaded kernel

    ; jump to Rust kernel entry (_start) at the load address 0x200000
    jmp 0x200000

halt_long:
    hlt
    jmp halt_long

print16:
    lodsb
    or al, al
    jz .done
    mov ah, 0x0E
    int 0x10
    jmp print16
.done:
    ret

disk_error:
    mov si, msg_err
    call print16
halt_disk:
    hlt
    jmp halt_disk

; ================= GDT (64-bit) =================
gdt64:
    dq 0                                          ; null
.code: equ $ - gdt64
    dq 0x0020980000000000                         ; 64-bit code segment
.data: equ $ - gdt64
    dq 0x0000920000000000                         ; data segment
.ptr:
    dw $ - gdt64 - 1
    dq gdt64

msg_load: db "retro_os stage-1: long mode -> kernel", 13, 10, 0
msg_err:  db "DISK ERROR", 13, 10, 0

times 510 - ($ - $$) db 0
dw 0xAA55
