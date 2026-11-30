//! GUI toolkit on top of the VESA framebuffer.
use crate::vesa::{Framebuffer, COLOR_BLACK, COLOR_BLUE, COLOR_GRAY, COLOR_WHITE};

#[derive(Copy, Clone)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

#[derive(Copy, Clone)]
pub struct Color(pub u32);

impl Color {
    pub const BLACK: Color = Color(COLOR_BLACK);
    pub const WHITE: Color = Color(COLOR_WHITE);
    pub const BLUE: Color  = Color(COLOR_BLUE);
    pub const GRAY: Color  = Color(COLOR_GRAY);
    pub const DARKGRAY: Color = Color(0x00_50_50_50);
}

pub fn draw_rect(fb: &mut Framebuffer, r: &Rect, color: Color) {
    unsafe { crate::vesa::fill_rect(fb, r.x, r.y, r.w, r.h, color.0); }
}

pub fn draw_pixel(fb: &mut Framebuffer, x: usize, y: usize, color: Color) {
    unsafe {
        if x < fb.width && y < fb.height {
            crate::vesa::put_pixel(fb, x, y, color.0);
        }
    }
}

/// A simple window with a title bar.
#[derive(Copy, Clone)]
pub struct Window {
    pub rect: Rect,
    pub title: &'static str,
    pub focused: bool,
}

impl Window {
    pub fn new(x: usize, y: usize, w: usize, h: usize, title: &'static str) -> Self {
        Self {
            rect: Rect { x, y, w, h },
            title,
            focused: true,
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        let r = &self.rect;
        let border = if self.focused { Color::BLUE } else { Color::GRAY };

        // Window frame
        draw_rect(fb, r, border);

        // Title bar
        let title_bar = Rect { x: r.x + 2, y: r.y + 2, w: r.w - 4, h: 18 };
        draw_rect(fb, &title_bar, Color::WHITE);

        // Client area
        let client = Rect { x: r.x + 2, y: r.y + 20, w: r.w - 4, h: r.h - 22 };
        draw_rect(fb, &client, Color::BLACK);

        // Title text (stub: draw a line of pixels)
        let mut cx = title_bar.x + 4;
        for byte in self.title.bytes() {
            draw_char(fb, cx, title_bar.y + 2, byte as char, Color::BLACK);
            cx += 8;
        }
    }

    pub fn contains(&self, x: usize, y: usize) -> bool {
        x >= self.rect.x && x < self.rect.x + self.rect.w &&
        y >= self.rect.y && y < self.rect.y + self.rect.h
    }
}

fn draw_char(fb: &mut Framebuffer, x: usize, y: usize, ch: char, color: Color) {
    // 5x7 bitmap font stub
    let pattern: u32 = match ch {
        'A'..='Z' | 'a'..='z' => 0b11111_10001_11111_10001_10001,
        '0'..='9' => 0b11111_10001_10001_10001_11111,
        ' ' => 0,
        _ => 0b11111,
    };
    for row in 0..7 {
        let bits = (pattern >> (row * 5)) & 0b11111;
        for col in 0..5 {
            if bits & (1 << col) != 0 {
                draw_pixel(fb, x + col as usize, y + row, color);
            }
        }
    }
}
