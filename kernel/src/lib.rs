#![no_std]
#![no_main]

mod arch;
mod jit;
mod vesa;
mod gui;
mod desktop;
mod fs;
mod syscall;
mod apps;
mod wifi;

use crate::desktop::Desktop;
use crate::syscall::sys_set_fb;

/// Entry point jumped to by the boot sector at the kernel load address (0x200000).
#[no_mangle]
pub extern "C" fn _start() -> ! {
    // Set up a stack.
    const TOP: usize = 0x200000 + 32 * 1024;
    unsafe {
        core::arch::asm!("mov rsp, {top}", top = const TOP, options(nostack, preserves_flags));
    }

    // --- VESA graphics ---
    let mut fb = unsafe { vesa::init_graphics().expect("VESA init failed") };
    let (fb_w, fb_h) = (fb.width, fb.height);
    unsafe { vesa::clear(&mut fb, crate::vesa::COLOR_BLACK) };
    sys_set_fb(fb);

    // --- desktop shell ---
    let mut desktop = Desktop::new(fb_w, fb_h);
    desktop.add_window(gui::Window::new(100, 80, 300, 200, "Terminal"));
    desktop.add_window(gui::Window::new(420, 100, 200, 150, "Files"));
    desktop.add_window(gui::Window::new(100, 300, 200, 100, "WiFi"));

    extern "C" {
        static mut _end: u8;
    }
    let ramdisk_addr: usize = unsafe { &mut _end as *mut u8 as usize };
    unsafe { crate::fs::init(ramdisk_addr as *const u8) };

    if let Some(files) = crate::fs::list_files() {
        // draw file list (stub)
    }

    // --- load apps ---
    if let Some(data) = crate::fs::read_file("shell.ruapp") {
        if let Some(app) = crate::apps::App::load(data) {
            let _ = app;
        }
    }
    if let Some(data) = crate::fs::read_file("nf_editor.nf") {
        if let Some(app) = crate::apps::App::load(data) {
            let _ = app;
        }
    }

    // --- WiFi ---
    crate::wifi::wifi_init();

    loop {
        unsafe { core::arch::asm!("hlt", options(nostack)); }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {
        unsafe { core::arch::asm!("hlt", options(nostack)); }
    }
}
