//! Minimal GUI types for VGA text mode.
//! No std, no alloc.

use crate::vga::Writer;

#[derive(Copy, Clone)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

#[derive(Copy, Clone)]
pub struct Color;

impl Color {
    pub const BLACK: Color = Color;
    pub const WHITE: Color = Color;
    pub const BLUE: Color  = Color;
    pub const GRAY: Color  = Color;
}

pub fn draw_rect(_wtr: &mut Writer, _r: &Rect, _color: Color) {
    // Text mode: layout is sequential; borders drawn with printable chars.
}

pub fn draw_pixel(_wtr: &mut Writer, _x: usize, _y: usize, _color: Color) {
    // Not applicable in text mode.
}

/// A window descriptor.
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

    pub fn draw(&self, wtr: &mut Writer) {
        // Draw a text box representing the window.
        let w = self.rect.w.min(76);
        // Top border
        for _ in 0..w {
            wtr.write_byte('#' as u8);
        }
        wtr.write_byte(b'\n');
        // Title line
        wtr.write_byte(b'#');
        let title = self.title.as_bytes();
        let tlen = title.len().min(w.saturating_sub(2));
        for i in 0..tlen {
            wtr.write_byte(title[i]);
        }
        for _ in 0..w.saturating_sub(2).saturating_sub(tlen) {
            wtr.write_byte(b' ');
        }
        wtr.write_byte(b'#');
        wtr.write_byte(b'\n');
        // Bottom border
        for _ in 0..w {
            wtr.write_byte('#' as u8);
        }
        wtr.write_byte(b'\n');
    }

    pub fn contains(&self, x: usize, y: usize) -> bool {
        x >= self.rect.x && x < self.rect.x + self.rect.w &&
        y >= self.rect.y && y < self.rect.y + self.rect.h
    }
}
