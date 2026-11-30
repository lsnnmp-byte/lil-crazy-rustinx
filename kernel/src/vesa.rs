//! VESA VBE framebuffer.
//! The boot sector (real mode) sets VESA mode 0x118 and stores key fields at
//! physical address 0x9100 before switching to long mode. The kernel reads them
//! here.

pub struct Framebuffer {
    pub base: *mut u32,
    pub width: usize,
    pub height: usize,
    pub pitch: usize,
    pub bpp: u8,
}

const FB_INFO_ADDR: usize = 0x9100;

pub unsafe fn init_graphics() -> Option<Framebuffer> {
    let fb_info_ptr = FB_INFO_ADDR as *const u8;
    let mode_flag = *fb_info_ptr.add(0x0B);
    if mode_flag != 0x01 {
        return None;
    }

    let base = *(fb_info_ptr.add(0x00) as *const u32) as *mut u32;
    let width = *(fb_info_ptr.add(0x04) as *const u16) as usize;
    let height = *(fb_info_ptr.add(0x06) as *const u16) as usize;
    let pitch = *(fb_info_ptr.add(0x08) as *const u16) as usize;
    let bpp = *fb_info_ptr.add(0x0A);

    Some(Framebuffer { base, width, height, pitch, bpp })
}

/// Clear the whole screen to a color.
pub unsafe fn clear(fb: &mut Framebuffer, color: u32) {
    let row_pixels = fb.pitch / 4;
    let pixels = row_pixels * fb.height;
    for i in 0..pixels {
        *fb.base.add(i) = color;
    }
}

/// Fill a rectangle.
pub unsafe fn fill_rect(fb: &mut Framebuffer, x: usize, y: usize, w: usize, h: usize, color: u32) {
    let row_pixels = fb.pitch / 4;
    for dy in 0..h {
        let py = y + dy;
        if py >= fb.height {
            break;
        }
        for dx in 0..w {
            let px = x + dx;
            if px >= fb.width {
                break;
            }
            *fb.base.add(py * row_pixels + px) = color;
        }
    }
}

/// Draw a pixel.
pub unsafe fn put_pixel(fb: &mut Framebuffer, x: usize, y: usize, color: u32) {
    if x < fb.width && y < fb.height {
        let row_pixels = fb.pitch / 4;
        *fb.base.add(y * row_pixels + x) = color;
    }
}

pub const COLOR_BLACK: u32 = 0x00_00_00_00;
pub const COLOR_WHITE: u32 = 0x00_FF_FF_FF;
pub const COLOR_BLUE: u32  = 0x00_00_00_FF;
pub const COLOR_GRAY: u32  = 0x00_C0_C0_C0;
pub const COLOR_DARKGRAY:u32 = 0x00_50_50_50;
pub const COLOR_GREEN: u32 = 0x00_00_FF_00;
pub const COLOR_RED: u32   = 0x00_FF_00_00;
