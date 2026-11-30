; boot.asm — from-scratch BIOS bootloader with VESA graphics.
; No GRUB, no multiboot2.
; Stage 1 (512 bytes, 0xAA55):
;   1. VESA: set 640x480@32bpp LFB mode, store FB info at 0x9100
;   2. Load kernel + RUFS ramdisk from disk sectors (INT 13h) to 0x200000
;   3. Enter protected mode, then long mode
;   4. Jump to kernel _start at 0x200000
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

    ; ---- VESA: get mode info for 0x118 (buffer at 0x9000) ----
    mov ax, 0x4F01
    mov cx, 0x118
    mov di, 0x9000
    int 0x10
    cmp ax, 0x004F
    jne .vesa_fail

    ; ---- VESA: set mode 0x118 with LFB ----
    mov ax, 0x4F02
    mov bx, 0x118 | 0x4000
    int 0x10
    cmp ax, 0x004F
    jne .vesa_fail

    ; ---- store FB info at 0x9100 for the kernel ----
    ; PhysBasePtr (4 bytes at VESA offset 40) -> 0x9100
    mov si, 0x9028
    mov ax, [si]
    mov [0x9100], ax
    mov ax, [si+2]
    mov [0x9102], ax

    ; width (offset 18) -> 0x9104
    mov ax, [0x9012]
    mov [0x9104], ax

    ; height (offset 20) -> 0x9106
    mov ax, [0x9014]
    mov [0x9106], ax

    ; pitch (offset 16) -> 0x9108
    mov ax, [0x9010]
    mov [0x9108], ax

    ; bpp (offset 25) -> 0x910A
    mov al, [0x9019]
    mov [0x910A], al

    ; mode flag -> 0x910B (0x01 = graphics mode available)
    mov byte [0x910B], 0x01
    jmp .vesa_ok
.vesa_fail:
    mov byte [0x910B], 0x00
.vesa_ok:

    ; ---- load kernel + ramdisk from disk to 0x2000:0x0000 ----
    mov ax, 0x2000
    mov es, ax
    xor bx, bx
    mov ah, 0x02
    mov al, 128
    mov ch, 0
    mov cl, 2
    mov dh, 0
    mov dl, 0x80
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
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    mov fs, ax
    mov gs, ax

    mov rsp, 0x200000 + 32 * 1024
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

gdt64:
    dq 0
.code: equ $ - gdt64
    dq 0x0020980000000000
.data: equ $ - gdt64
    dq 0x0000920000000000
.ptr:
    dw $ - gdt64 - 1
    dq gdt64

msg_load: db "retro_os stage-1: VESA -> long mode -> kernel", 13, 10, 0
msg_err:  db "DISK ERROR", 13, 10, 0

times 510 - ($ - $$) db 0
dw 0xAA55
