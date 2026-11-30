//! App loader for `.ruapp` packages.
//! Format (see ruapp_format.md):
//!   [RuAppHeader][payload bytes...]
//!
//! The kernel copies the payload to a userspace task slot and transfers control
//! to its entry point. Apps are cooperatively multitasked and call kernel
//! syscalls via int 0x80.

pub struct RuAppHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub entry_offset: u32,
    pub payload_size: u32,
    pub name: [u8; 32],
}

pub struct App<'a> {
    pub name: &'a str,
    pub entry: usize,
    pub stack_top: usize,
}

impl<'a> App<'a> {
    pub fn load(data: &'a [u8]) -> Option<Self> {
        if data.len() < core::mem::size_of::<RuAppHeader>() {
            return None;
        }
        unsafe {
            let hdr = &*(data.as_ptr() as *const RuAppHeader);
            if hdr.magic != *b"RUAP" {
                return None;
            }
            let name = core::str::from_utf8(&hdr.name).unwrap_or("app")
                .trim_end_matches('\0');
            let entry = hdr.entry_offset as usize;
            let payload_size = hdr.payload_size as usize;
            let hdr_size = core::mem::size_of::<RuAppHeader>();
            if data.len() < hdr_size + payload_size {
                return None;
            }
            let payload = &data[hdr_size..hdr_size + payload_size];
            // Place payload at a fixed userspace slot for this demo.
            const APP_LOAD_ADDR: usize = 0x3000_0000;
            unsafe {
                core::ptr::copy_nonoverlapping(payload.as_ptr(), APP_LOAD_ADDR as *mut u8, payload.len());
            }
            Some(Self {
                name,
                entry: APP_LOAD_ADDR + entry,
                stack_top: APP_LOAD_ADDR + 0x1000,
            })
        }
    }

    /// Jump into the app. Does not return.
    pub unsafe fn run(&self) -> ! {
        core::arch::asm!(
            "mov rsp, {stack}\n"
            "jmp {entry}",
            stack = const self.stack_top,
            entry = const self.entry,
            options(noreturn, nostack)
        );
    }
}
