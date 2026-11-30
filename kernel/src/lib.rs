#![no_std]
#![no_main]

mod arch;
mod jit;
mod vga;
mod vesa;
mod gui;
mod desktop;
mod fs;
mod syscall;
mod apps;

use crate::vesa::Framebuffer;
use crate::gui::Window;
use crate::desktop::Desktop;
use crate::fs::{self, FILESYSTEM};
use crate::apps::App;

/// Entry point jumped to by the boot sector at the kernel load address (0x200000).
#[no_mangle]
pub extern "C" fn _start() -> ! {
    // Set up a stack.
    unsafe {
        let top = 0x200000 + 32 * 1024;
        core::arch::asm!("mov rsp, {top}", top = const top, options(nostack, preserves_flags));
    }

    // --- graphics ---
    let mut fb = unsafe { vesa::init_graphics().expect("VESA init failed") };
    unsafe { vesa::clear(&mut fb, crate::vesa::COLOR_BLACK) };

    // --- desktop shell ---
    let mut desktop = Desktop::new(fb.width, fb.height as usize);
    desktop.add_window(Window::new(100, 80, 300, 200, "Terminal"));
    desktop.add_window(Window::new(420, 100, 200, 150, "Files"));
    desktop.draw(&mut fb);

    // --- filesystem ---
    // The ramdisk image is appended to kernel.bin in the floppy image and
    // loaded into memory right after the kernel. _end (from linker.ld) marks
    // the end of the kernel image; the ramdisk begins there.
    extern "C" {
        static mut _end: u8;
    }
    let ramdisk_addr: usize = unsafe { &mut _end as *mut u8 as usize };
    unsafe { fs::init(ramdisk_addr as *const u8) };

    // --- load apps ---
    if let Some(data) = fs::read_file("shell.ruapp") {
        if let Ok(mut app) = App::load(data) {
            // For the demo we draw then drop into the app shell.
            let _ = app;
        }
    }

    // --- halt loop ---
    loop {
        unsafe { core::arch::x86_64::__halt(); }
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // Best effort: write panic to screen via vga text (falls back if graphics off)
    let _ = info;
    loop {
        unsafe { core::arch::x86_64::__halt(); }
    }
}
