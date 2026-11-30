//! Syscall interface between user apps and the kernel.
//! Apps trigger int 0x80 with the syscall number in eax and args in ebx/ecx/edx.

#[repr(u32)]
pub enum Syscall {
    PutChar = 0,
    PutStr = 1,
    ClearScreen = 2,
    DrawRect = 3,
    Exit = 4,
}

pub fn sys_put_char(c: u8) {
    let c32 = c as u32;
    unsafe {
        core::arch::asm!(
            "mov ebx, {0}",
            "int 0x80",
            in(reg) c32,
            in("eax") Syscall::PutChar as u32,
            options(nostack, preserves_flags)
        );
    }
}

pub fn sys_put_str(s: &str) {
    for b in s.bytes() {
        sys_put_char(b);
    }
}

pub fn sys_exit() -> ! {
    unsafe {
        core::arch::asm!("int 0x80",
                         in("eax") Syscall::Exit as u32,
                         options(nostack, noreturn));
    }
}
