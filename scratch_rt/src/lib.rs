//! Scratch-Lite v3.0 — lightweight Rust bytecode VM backend.
//! Compiles block programs to compact bytecode, runs in a tight Rust loop.
//! No mmap/exec memory — pure bytecode interpreter, safe and tiny.
//! Called from Python via ctypes.

use std::slice;

pub const OP_NOP: u8 = 0;
pub const OP_MOVE: u8 = 1;
pub const OP_TURN: u8 = 2;
pub const OP_GOTO: u8 = 3;
pub const OP_SAY: u8 = 4;
pub const OP_WAIT: u8 = 5;
pub const OP_REPEAT: u8 = 6;
pub const OP_END: u8 = 7;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Block {
    pub opcode: u8,
    pub arg: i64,
}

type HostFn = unsafe extern "C" fn(i64);
static mut HOSTS: [Option<HostFn>; 8] = [None; 8];

#[no_mangle]
pub extern "C" fn scratch_set_host(idx: u8, f: HostFn) {
    unsafe { HOSTS[idx as usize] = Some(f); }
}

#[no_mangle]
pub extern "C" fn scratch_compile(blocks: *const Block, n: usize) -> *mut u8 {
    if blocks.is_null() || n == 0 {
        return std::ptr::null_mut();
    }
    let slice = unsafe { slice::from_raw_parts(blocks, n) };
    // Pre-allocate with capacity, copy blocks, append terminator
    let mut code: Vec<Block> = Vec::with_capacity(n + 1);
    code.extend_from_slice(slice);
    code.push(Block { opcode: OP_END, arg: 0 });
    let boxed = Box::new(code);
    Box::into_raw(boxed) as *mut u8
}

#[no_mangle]
pub extern "C" fn scratch_run(code: *mut u8) {
    if code.is_null() {
        return;
    }
    // Borrow only — do NOT consume. Caller owns free via scratch_free.
    let vm = unsafe { &* (code as *mut Vec<Block>) };
    for b in vm.iter() {
        match b.opcode {
            OP_MOVE => unsafe { if let Some(f) = HOSTS[0] { f(b.arg); } }
            OP_TURN => unsafe { if let Some(f) = HOSTS[1] { f(b.arg); } }
            OP_GOTO => unsafe { if let Some(f) = HOSTS[2] { f(b.arg); } }
            OP_SAY => unsafe { if let Some(f) = HOSTS[3] { f(b.arg); } }
            OP_WAIT => unsafe { if let Some(f) = HOSTS[4] { f(b.arg); } }
            OP_REPEAT => {
                // Repeat is handled by Python side (expands repeat blocks before compile)
                // If reached here as a single block, just run its arg once as a no-op guard
            }
            OP_END | OP_NOP => {}
            _ => {}
        }
    }
    // vm dropped here frees the Vec
}

#[no_mangle]
pub extern "C" fn scratch_free(code: *mut u8) {
    if code.is_null() {
        return;
    }
    unsafe { let _ = Box::from_raw(code as *mut Vec<Block>); }
}

#[no_mangle]
pub extern "C" fn scratch_version() -> *const u8 {
    b"3.0.0\0".as_ptr()
}
