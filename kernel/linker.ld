/* linker.ld — Linker script for the retro_os kernel.
 *
 * Places the multiboot2 header at the very start of .text (within the first
 * 8 KiB so GRUB's multiboot2 scan finds it), and sets the entry point to
 * _start (defined in boot.asm).
 */

ENTRY(_start)

SECTIONS
{
    /* Kernel is loaded at 0x200000 by the boot sector. */
    . = 0x200000;

    .multiboot2_header ALIGN(8) : {
        KEEP(*(.multiboot2_header))
    }

    .text ALIGN(4K) : {
        *(.text)
    }

    .rodata ALIGN(4K) : {
        *(.rodata)
    }

    .data ALIGN(4K) : {
        *(.data)
    }

    .bss ALIGN(4K) : {
        *(COMMON)
        *(.bss)
    }

    _end = .;

    /DISCARD/ : {
        *(.eh_frame)
        *(.gcc_except_table)
    }
}
