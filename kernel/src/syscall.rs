//! Syscall interface between user apps and the kernel.
//! syscall_dispatch is called from syscall_handler.asm with rdi = pointer to
//! saved register frame on the stack.

use crate::vga::Writer;
use crate::wifi::{WIFI, WifiDriver};

// Register frame offsets from the pointer passed in rdi
const OFF_RAX: usize = 104;
const OFF_RBX: usize = 96;
const OFF_RCX: usize = 88;
const OFF_RDX: usize = 80;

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
                // put_char: rbx = char
                sys_put_char(rbx as u8);
                0
            }
            1 => {
                // put_str: rbx = pointer to NUL string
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
                // draw_rect: rbx=x, rcx=y, rdx=(w<<16)|h
                let x = rbx as usize;
                let y = rcx as usize;
                let packed = rdx;
                let w = (packed >> 16) as usize;
                let h = (packed & 0xFFFF) as usize;
                sys_draw_rect(x, y, w, h);
                0
            }
            5 => {
                // net_send: rbx=ptr, rcx=len, rdx=port
                let ptr = rbx as *const u8;
                let len = rcx as usize;
                let port = rdx as u16;
                let slice = core::slice::from_raw_parts(ptr, len);
                sys_net_send(slice, port) as u64
            }
            6 => {
                // net_recv: rbx=ptr, rcx=len, rdx=port
                let ptr = rbx as *mut u8;
                let len = rcx as usize;
                let port = rdx as u16;
                let buf = core::slice::from_raw_parts_mut(ptr, len);
                sys_net_recv(buf, port) as u64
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
    let mut w = Writer::new();
    w.write_byte(c);
}

fn sys_put_str(s: &str) {
    let mut w = Writer::new();
    w.write_str(s);
}

fn sys_clear_screen() {
    let mut w = Writer::new();
    w.clear();
}

fn sys_draw_rect(x: usize, y: usize, w: usize, h: usize) {
    let mut writer = Writer::new();
    writer.write_str("draw_rect(");
    writer.write_u64(x as u64);
    writer.write_str(", ");
    writer.write_u64(y as u64);
    writer.write_str(", ");
    writer.write_u64(w as u64);
    writer.write_str(", ");
    writer.write_u64(h as u64);
    writer.write_str(")\n");
}

fn sys_net_send(data: &[u8], port: u16) -> bool {
    unsafe {
        if let Some(ref mut wifi) = WIFI {
            wifi.send(data, port)
        } else {
            false
        }
    }
}

fn sys_net_recv(buf: &mut [u8], port: u16) -> usize {
    unsafe {
        if let Some(ref mut wifi) = WIFI {
            match wifi.recv(buf, port) {
                Some(n) => n,
                None => 0,
            }
        } else {
            0
        }
    }
}

fn sys_exit() -> ! {
    loop {
        unsafe { core::arch::asm!("hlt", options(nostack)); }
    }
}
