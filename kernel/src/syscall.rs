//! Syscall interface between user apps and the kernel.
//! syscall_dispatch is called from syscall_handler.asm with rdi = pointer to
//! saved register frame on the stack.

use crate::vga::Writer;

// Register frame offsets from the pointer passed in rdi
const OFF_RAX: usize = 104;
const OFF_RBX: usize = 96;
const OFF_RCX: usize = 88;
const OFF_RDX: usize = 80;

// VGA text buffer base
static mut VGA_BASE: *mut u16 = 0xB8000 as *mut u16;

pub fn sys_set_vga_base(base: *mut u16) {
    unsafe { VGA_BASE = base; }
}

// Called from syscall_handler assembly.
// rdi = pointer to saved register frame.
// Returns result by modifying [rdi + OFF_RAX].
#[no_mangle]
pub extern "C" fn syscall_dispatch(regs: *mut u64) {
    if regs.is_null() {
        return;
    }

    unsafe {
        let rax = regs.add(OFF_RAX).read();
        let rbx = regs.add(OFF_RBX).read();
        let rcx = regs.add(OFF_RCX).read();
        let rdx = regs.add(OFF_RDX).read();

        // Handle exit separately (never returns)
        if rax == 4 {
            sys_exit();
        }

        let result: u64 = match rax {
            0 => {
                sys_put_char(rbx as u8);
                0
            }
            1 => {
                let ptr = rbx as *const u8;
                let len = c_str_len(ptr);
                let slice = core::slice::from_raw_parts(ptr, len);
                if let Ok(s) = core::str::from_utf8(slice) {
                    sys_put_str(s);
                }
                0
            }
            2 => {
                sys_clear_screen();
                0
            }
            3 => {
                let x = rbx as usize;
                let y = rcx as usize;
                let packed = rdx;
                let w = (packed >> 16) as usize;
                let h = (packed & 0xFFFF) as usize;
                sys_draw_rect(x, y, w, h);
                0
            }
            5 => {
                let _ = (rbx, rcx, rdx);
                0
            }
            6 => {
                let _ = (rbx, rcx, rdx);
                0
            }
            _ => 0xFFFFFFFF,
        };

        regs.add(OFF_RAX).write(result);
    }
}

fn c_str_len(ptr: *const u8) -> usize {
    let mut len = 0;
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
    }
    len
}

fn sys_put_char(c: u8) {
    unsafe {
        let base = VGA_BASE;
        if base.is_null() { return; }
        // Simple: write at position 0 (stub - no cursor tracking)
        base.add(0).write(((0x0F as u16) << 8) | c as u16);
    }
}

fn sys_put_str(s: &str) {
    unsafe {
        let base = VGA_BASE;
        if base.is_null() { return; }
        let mut offset = 0;
        for b in s.bytes() {
            match b {
                b'\n' => {
                    offset = (offset / 80 + 1) * 80;
                }
                byte => {
                    if offset < 80 * 25 {
                        base.add(offset).write(((0x0F as u16) << 8) | byte as u16);
                    }
                    offset += 1;
                }
            }
        }
    }
}

fn sys_clear_screen() {
    unsafe {
        let base = VGA_BASE;
        if base.is_null() { return; }
        for i in 0..(80 * 25) {
            base.add(i).write(0x0F20);
        }
    }
}

fn sys_draw_rect(x: usize, y: usize, w: usize, h: usize) {
    unsafe {
        let base = VGA_BASE;
        if base.is_null() { return; }
        // Draw a text box
        for dy in 0..h {
            let py = y + dy;
            if py >= 25 { break; }
            for dx in 0..w {
                let px = x + dx;
                if px >= 80 { break; }
                let ch = if dy == 0 || dy == h - 1 { b'#' } else if dx == 0 || dx == w - 1 { b'#' } else { b' ' };
                base.add(py * 80 + px).write(((0x0F as u16) << 8) | ch as u16);
            }
        }
    }
}

fn sys_exit() -> ! {
    loop {
        unsafe { core::arch::asm!("hlt", options(nostack)); }
    }
}
