//! Minimal IDT (Interrupt Descriptor Table) stubs.
//! Real interrupt handling is beyond this skeleton; we just install a null IDT.

use core::arch::x86_64::_mm_lfence;

#[derive(Copy, Clone)]
#[repr(C, packed)]
struct IdtEntry {
    offset_low: u16,
    selector: u16,
    ist: u8,
    type_attr: u8,
    offset_mid: u16,
    offset_high: u32,
    zero: u32,
}

#[repr(C, packed)]
struct IdtPtr {
    limit: u16,
    base: u64,
}

static mut IDT: [IdtEntry; 256] = [IdtEntry {
    offset_low: 0,
    selector: 0,
    ist: 0,
    type_attr: 0,
    offset_mid: 0,
    offset_high: 0,
    zero: 0,
}; 256];

extern "C" {
    /// Stub ISR provided by boot.asm.
    fn isr_stub();
}

pub fn init() {
    unsafe {
        for entry in IDT.iter_mut().take(256) {
            entry.offset_low = isr_stub as u64 as u16;
            entry.selector = 0x08; // kernel code segment
            entry.ist = 0;
            entry.type_attr = 0x8E; // present, ring0, 32-bit interrupt gate
            entry.offset_mid = (isr_stub as u64 >> 16) as u16;
            entry.offset_high = (isr_stub as u64 >> 32) as u32;
            entry.zero = 0;
        }

        let ptr = IdtPtr {
            limit: (core::mem::size_of::<[IdtEntry; 256]>() - 1) as u16,
            base: IDT.as_ptr() as u64,
        };

        core::arch::asm!("lidt [{0}]", in(reg) &ptr as *const IdtPtr as u64, options(nostack, preserves_flags));
        _mm_lfence();
    }
}
