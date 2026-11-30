//! Scratch-Lite v3.0 Rust runtime (bytecode JIT compiler + VM).
//! Compiles block programs to compact bytecode, executed by a tight Rust loop.
//! Called from Python via ctypes. No executable memory needed.
//! Core tkinter UI/logic unchanged.

use std::slice;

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

#[repr(C)]
pub struct VMCode {
    code: Vec<Block>,
}

type HostFn = unsafe extern "C" fn(i64);
static mut HOSTS: [Option<HostFn>; 8] = [None; 8];

#[no_mangle]
pub extern "C" fn scratch_set_host(idx: u8, f: HostFn) {
    unsafe { HOSTS[idx as usize] = Some(f); }
}

unsafe fn call_host(idx: usize, arg: i64) {
    if let Some(f) = HOSTS[idx] {
        f(arg);
    }
}

fn exec_block(b: &Block) {
    match b.opcode {
        OP_MOVE => unsafe { call_host(0, b.arg); }
        OP_TURN => unsafe { call_host(1, b.arg); }
        OP_GOTO => unsafe { call_host(2, b.arg); }
        OP_SAY => unsafe { call_host(3, b.arg); }
        OP_WAIT => unsafe { call_host(4, b.arg); }
        _ => {}
    }
}

#[no_mangle]
pub extern "C" fn scratch_compile(blocks: *const Block, n: usize) -> *mut u8 {
    if blocks.is_null() || n == 0 {
        return std::ptr::null_mut();
    }
    let slice = unsafe { slice::from_raw_parts(blocks, n) };
    let vm = Box::new(VMCode { code: slice.to_vec() });
    Box::into_raw(vm) as *mut u8
}

#[no_mangle]
pub extern "C" fn scratch_run(code: *mut u8) {
    if code.is_null() {
        return;
    }
    let vm = unsafe { Box::from_raw(code as *mut VMCode) };
    let cs = &vm.code;
    let mut pc: usize = 0;
    while pc < cs.len() {
        let b = cs[pc];
        match b.opcode {
            OP_MOVE => unsafe { call_host(0, b.arg); }
            OP_TURN => unsafe { call_host(1, b.arg); }
            OP_GOTO => unsafe { call_host(2, b.arg); }
            OP_SAY => unsafe { call_host(3, b.arg); }
            OP_WAIT => unsafe { call_host(4, b.arg); }
            OP_REPEAT => {
                let count = b.arg;
                let mut end = pc + 1;
                while end < cs.len() && cs[end].opcode != OP_END {
                    end += 1;
                }
                for _ in 0..count {
                    for i in (pc + 1)..end {
                        exec_block(&cs[i]);
                    }
                }
                pc = end;
            }
            OP_END => break,
            _ => {}
        }
        pc += 1;
    }
    std::mem::forget(vm); // caller owns free via scratch_free
}

#[no_mangle]
pub extern "C" fn scratch_free(code: *mut u8) {
    if code.is_null() {
        return;
    }
    unsafe { let _ = Box::from_raw(code as *mut VMCode); }
}
