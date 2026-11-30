//! JIT demonstration module.
//! Calls into a C function (c/jit_helper.c) that allocates executable memory
//! and runs a tiny trampoline. In a real kernel this would JIT-compile guest
//! code at runtime and execute it.

extern "C" {
    /// Defined in c/jit_helper.c. Returns a small integer to prove the JIT
    /// trampoline ran.
    fn jit_run_trampoline() -> u64;
}

/// Call the C JIT helper and return its result.
pub fn run_jit_demo() -> u64 {
    unsafe { jit_run_trampoline() }
}
