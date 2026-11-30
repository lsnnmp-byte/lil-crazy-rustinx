//! VESA VBE framebuffer setup.
//! Requests a 640x480 32-bit linear framebuffer via BIOS int 0x10 (AX=0x4F02).

use core::arch::x86_64::_mm_lfence;

#[repr(C, packed)]
struct VbeInfoBlock {
    signature: [u8; 4],       // "VESA"
    version: u16,
    oem_string: *const u8,
    capabilities: [u8; 4],
    video_mode_ptr: *const u16,
    total_memory: u16,
    _reserved: [u8; 232],
}

#[repr(C, packed)]
struct VbeModeInfo {
    attributes: u16,
    win_a: u8,
    win_b: u8,
    win_granularity: u16,
    win_size: u16,
    win_a_segment: u16,
    win_b_segment: u16,
    win_func_ptr: *const u8,
    pitch: u16,
    width: u16,
    height: u16,
    w_char: u8,
    y_char: u8,
    planes: u8,
    bpp: u8,
    banks: u8,
    memory_model: u8,
    bank_size: u8,
    image_pages: u8,
    _reserved0: u8,
    red_mask: u8,
    red_position: u8,
    green_mask: u8,
    green_position: u8,
    blue_mask: u8,
    blue_position: u8,
    rsvd_mask: u8,
    rsvd_position: u8,
    direct_color_attributes: u8,
    lfb_base: u32,
    _reserved1: [u8; 212],
}

pub struct Framebuffer {
    pub base: *mut u32,
    pub width: usize,
    pub height: u16,
    pub pitch: usize,
}

impl Framebuffer {
    pub unsafe fn pixel(&mut self, x: usize, y: usize) -> &mut u32 {
        &mut *self.base.add(y * (self.pitch / 4) + x)
    }
}

pub unsafe fn init_graphics() -> Option<Framebuffer> {
    // Try VBE mode 0x118 = 640x480@32bpp LFB
    let mode: u16 = 0x118;
    let mut info: VbeModeInfo = core::mem::zeroed();

    core::arch::asm!(
        "int 0x10",
        in("eax") 0x4F00u32 | (mode as u32) << 16,   // not used; we use 0x4F01 below
        inout("edi") &mut info as *mut VbeModeInfo as usize,
        options(nostack)
    );

    // Set video mode
    let mut ax: u16;
    core::arch::asm!(
        "mov ax, 0x4F02\n"
        "int 0x10",
        inout("eax") (0x4F00u32 | (mode as u32 | 0x4000) << 8) => ax,
        options(nostack, preserves_flags)
    );
    let _ = ax;

    let fb = Framebuffer {
        base: info.lfb_base as *mut u32,
        width: info.width as usize,
        height: info.height,
        pitch: info.pitch as usize,
    };
    _mm_lfence();
    Some(fb)
}

/// Clear the whole screen to a color.
pub unsafe fn clear(fb: &mut Framebuffer, color: u32) {
    let pixels = (fb.width * fb.height as usize);
    for i in 0..pixels {
        *fb.base.add(i) = color;
    }
}

/// Fill a rectangle.
pub unsafe fn fill_rect(fb: &mut Framebuffer, x: usize, y: usize, w: usize, h: usize, color: u32) {
    for dy in 0..h {
        for dx in 0..w {
            let px = x + dx;
            let py = y + dy;
            if px < fb.width && py < fb.height as usize {
                *fb.pixel(px, py) = color;
            }
        }
    }
}

pub const COLOR_BLACK: u32 = 0x00_00_00_00;
pub const COLOR_WHITE: u32 = 0x00_FF_FF_FF;
pub const COLOR_BLUE: u32  = 0x00_00_00_FF;
pub const COLOR_GRAY: u32  = 0x00_C0_C0_C0;
pub const COLOR_DARKGRAY:u32 = 0x00_50_50_50;
pub const COLOR_GREEN: u32 = 0x00_00_FF_00;
