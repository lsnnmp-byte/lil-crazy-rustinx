//! Minimal GDT (Global Descriptor Table) setup for x86_64.
//! In long mode segmentation is mostly flat/unused, but we still load a GDT.

use core::arch::x86_64::_mm_lfence;

#[repr(C, packed)]
struct GdtPtr {
    limit: u16,
    base: u64,
}

#[repr(C, packed)]
struct GdtEntry {
    limit_low: u16,
    base_low: u16,
    base_mid: u8,
    access: u8,
    flags: u8,
    base_high: u8,
}

impl GdtEntry {
    const fn null() -> Self {
        GdtEntry {
            limit_low: 0,
            base_low: 0,
            base_mid: 0,
            access: 0,
            flags: 0,
            base_high: 0,
        }
    }

    const fn code() -> Self {
        GdtEntry {
            limit_low: 0xFFFF,
            base_low: 0,
            base_mid: 0,
            access: 0x9A, // present, ring0, code, executable, readable
            flags: 0x20,  // 64-bit code segment
            base_high: 0,
        }
    }

    const fn data() -> Self {
        GdtEntry {
            limit_low: 0xFFFF,
            base_low: 0,
            base_mid: 0,
            access: 0x92, // present, ring0, data, writable
            flags: 0x00,
            base_high: 0,
        }
    }
}

static mut GDT: [GdtEntry; 3] = [
    GdtEntry::null(),
    GdtEntry::code(),
    GdtEntry::data(),
];

pub fn init() {
    unsafe {
        let ptr = GdtPtr {
            limit: (core::mem::size_of::<[GdtEntry; 3]>() - 1) as u16,
            base: GDT.as_ptr() as u64,
        };

        core::arch::asm!("lgdt [{0}]", in(reg) &ptr as *const GdtPtr as u64, options(nostack, preserves_flags));
        _mm_lfence();

        // Reload segment registers to point at the new GDT.
        core::arch::asm!("mov ax, 0x10
                          mov ds, ax
                          mov es, ax
                          mov ss, ax
                          mov fs, ax
                          mov gs, ax", out("ax") _ => {}, options(nostack));
    }
}
