#![no_std]
#![no_main]

mod arch;
mod jit;
mod vga;
mod gui;
mod desktop;
mod fs;
mod syscall;
mod apps;
mod wifi;

use crate::vga::Writer;
use crate::desktop::Desktop;
use crate::apps::App;
use crate::wifi::{WIFI, WifiDriver};

/// Entry point jumped to by the boot sector at the kernel load address (0x200000).
#[no_mangle]
pub extern "C" fn _start() -> ! {
    // Set up a stack.
    const TOP: usize = 0x200000 + 32 * 1024;
    unsafe {
        core::arch::asm!("mov rsp, {top}", top = const TOP, options(nostack, preserves_flags));
    }

    // --- VGA text-mode desktop ---
    let mut writer = Writer::new();
    writer.clear();
    writer.write_str("retro_os v1.0.0\n");
    writer.write_str("kernel: Rust (freestanding, no_std)\n");
    writer.write_str("boot:   pure BIOS (no GRUB)\n");
    writer.write_str("video:  VGA text mode (0xB8000)\n\n");

    // --- desktop shell (text mode) ---
    let mut desktop = Desktop::new(80, 25);
    desktop.add_window(gui::Window::new(2, 3, 40, 12, "Terminal"));
    desktop.add_window(gui::Window::new(44, 5, 32, 10, "Files"));
    desktop.add_window(gui::Window::new(2, 16, 40, 8, "WiFi"));
    desktop.draw(&mut writer);

    // --- filesystem ---
    writer.write_str("\n>>> filesystem: checking ramdisk <<<\n");
    extern "C" {
        static mut _end: u8;
    }
    let ramdisk_addr: usize = unsafe { &mut _end as *mut u8 as usize };
    unsafe { crate::fs::init(ramdisk_addr as *const u8) };

    if let Some(files) = crate::fs::list_files() {
        writer.write_str("apps found: ");
        for f in files.iter() {
            writer.write_str(*f);
            writer.write_str(" ");
        }
        writer.write_str("\n");
    } else {
        writer.write_str("no ramdisk or empty filesystem\n");
    }

    // --- load apps (.ruapp and .nf) ---
    if let Some(data) = crate::fs::read_file("shell.ruapp") {
        if let Some(app) = crate::apps::App::load(data) {
            writer.write_str("loaded .ruapp: ");
            writer.write_str(app.name);
            writer.write_str("\n");
            let _ = app;
        }
    }
    if let Some(data) = crate::fs::read_file("nf_editor.nf") {
        if let Some(app) = crate::apps::App::load(data) {
            writer.write_str("loaded .nf: ");
            writer.write_str(app.name);
            writer.write_str("\n");
            let _ = app;
        }
    }

    // --- WiFi ---
    writer.write_str("\n>>> wifi: initializing <<<\n");
    crate::wifi::wifi_init();
    unsafe {
        if let Some(ref wifi) = WIFI {
            if wifi.is_connected() {
                writer.write_str("wifi: connected\n");
            } else {
                writer.write_str("wifi: not connected (use pkg to configure)\n");
            }
        }
    }

    writer.write_str("\n>>> kernel ready <<<\n");

    // --- halt loop ---
    loop {
        unsafe { core::arch::asm!("hlt", options(nostack)); }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    let mut writer = Writer::new();
    writer.write_str("PANIC\n");
    loop {
        unsafe { core::arch::asm!("hlt", options(nostack)); }
    }
}
