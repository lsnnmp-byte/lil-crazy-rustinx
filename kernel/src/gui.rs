//! Minimal GUI toolkit for VGA text mode (80x25).
use crate::vga::{Writer, COLOR_BLACK, COLOR_BLUE, COLOR_GRAY, COLOR_WHITE};

#[derive(Copy, Clone)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}

pub struct Color(pub u8);

impl Color {
    pub const BLACK: Color = Color(COLOR_BLACK);
    pub const WHITE: Color = Color(COLOR_WHITE);
    pub const BLUE: Color  = Color(COLOR_BLUE);
    pub const GRAY: Color  = Color(COLOR_GRAY);
    pub const DARKGRAY: Color = Color(0x08);
}

#[derive(Copy, Clone)]
pub struct Window {
    pub rect: Rect,
    pub title: &'static str,
    pub focused: bool,
}

impl Window {
    pub fn new(x: usize, y: usize, w: usize, h: usize, title: &'static str) -> Self {
        Self { rect: Rect { x, y, w, h }, title, focused: true }
    }

    pub fn draw(&self, wtr: &mut Writer) {
        let r = &self.rect;
        let border_char = if self.focused { '#' } else { '.' };

        // Top border
        for _ in 0..r.w.min(76) { wtr.write_byte(border_char as u8); }
        wtr.write_byte(b'\n');

        // Title line
        wtr.write_byte(border_char as u8);
        let title = self.title.as_bytes();
        let tlen = title.len().min(r.w.saturating_sub(2));
        for i in 0..tlen { wtr.write_byte(title[i]); }
        for _ in 0..r.w.saturating_sub(2).saturating_sub(tlen) { wtr.write_byte(b' '); }
        wtr.write_byte(border_char as u8);
        wtr.write_byte(b'\n');

        // Bottom border
        for _ in 0..r.w.min(76) { wtr.write_byte(border_char as u8); }
        wtr.write_byte(b'\n');
    }

    pub fn contains(&self, x: usize, y: usize) -> bool {
        x >= self.rect.x && x < self.rect.x + self.rect.w &&
        y >= self.rect.y && y < self.rect.y + self.rect.h
    }
}

pub fn draw_rect(_wtr: &mut Writer, _r: &Rect, _color: Color) {
    // Text mode: borders drawn with characters in Window::draw.
}

pub fn draw_pixel(_wtr: &mut Writer, _x: usize, _y: usize, _color: Color) {
    // Not applicable in text mode.
}
