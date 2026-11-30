#![no_std]
#![no_main]            // entry point is provided by boot.asm (_start -> rust_main)

mod arch;
mod jit;
mod vga;

use crate::vga::Writer;
use crate::arch::gdt;
use crate::arch::idt;

// Kernel stack, set up by boot.asm before jumping here.
#[repr(align(16))]
struct Stack([u8; 16384]);
static mut KERNEL_STACK: Stack = Stack([0; 16384]);

/// Entry point jumped to by the boot sector at the kernel load address (0x200000).
#[no_mangle]
pub extern "C" fn _start() -> ! {
    // Set up our own stack (belt-and-braces; boot.asm already did this).
    unsafe {
        let top = &mut KERNEL_STACK as *mut Stack as usize + 16384;
        core::arch::asm!("mov rsp, {top}", top = const top, options(nostack, preserves_flags));
    }

    gdt::init();
    idt::init();

    let mut writer = Writer::new();
    writer.clear();
    writer.write_str("retro_os v0.1.0\n");
    writer.write_str("kernel: Rust (freestanding, no_std)\n");
    writer.write_str("boot:   GRUB multiboot2 + NASM\n");

    // Demonstrate the C JIT helper (linked from c/jit_helper.c).
    let result = jit::run_jit_demo();
    writer.write_str("jit demo result: ");
    writer.write_u64(result as u64);
    writer.write_str("\n");

    writer.write_str(">>> kernel halted <<<\n");

    loop {
        unsafe { core::arch::x86_64::__halt(); }
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let mut writer = Writer::new();
    writer.write_str("PANIC: ");
    if let Some(loc) = info.location() {
        writer.write_str(loc.file());
        writer.write_str(":");
        writer.write_u64(loc.line() as u64);
        writer.write_str(":");
        writer.write_u64(loc.column() as u64);
        writer.write_str(" ");
    }
    if let Some(msg) = info.message() {
        writer.write_str(msg.as_str());
    }
    writer.write_str("\n>>> halted <<<\n");
    loop {
        unsafe { core::arch::x86_64::__halt(); }
    }
}
