//! Desktop shell with VESA graphics.

use crate::vesa::Framebuffer;
use crate::gui::{self, Color, Rect, Window};

pub struct Desktop {
    pub width: usize,
    pub height: usize,
    pub windows: [Option<Window>; 8],
    pub window_count: usize,
    pub taskbar_height: usize,
}

impl Desktop {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            width: w,
            height: h,
            windows: [None; 8],
            window_count: 0,
            taskbar_height: 30,
        }
    }

    pub fn add_window(&mut self, win: Window) {
        if self.window_count < 8 {
            self.windows[self.window_count] = Some(win);
            self.window_count += 1;
        }
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        // Desktop background
        gui::draw_rect(
            fb,
            &Rect { x: 0, y: 0, w: self.width, h: self.height - self.taskbar_height },
            Color(0x00_20_40_80),
        );

        // Draw windows
        for i in 0..self.window_count {
            if let Some(win) = &self.windows[i] {
                win.draw(fb);
            }
        }

        // Taskbar
        let tb = Rect {
            x: 0,
            y: self.height - self.taskbar_height,
            w: self.width,
            h: self.taskbar_height,
        };
        gui::draw_rect(fb, &tb, Color::GRAY);

        // Start button
        let start = Rect {
            x: 4,
            y: self.height - self.taskbar_height + 4,
            w: 70,
            h: self.taskbar_height - 8,
        };
        gui::draw_rect(fb, &start, Color::BLUE);
        let mut cx = start.x + 6;
        for byte in b"START" {
            if cx + 6 > start.x + start.w { break; }
            draw_char(fb, cx, start.y + 4, *byte as char, Color::WHITE);
            cx += 8;
        }

        // Window tabs
        let mut tab_x = 80;
        for i in 0..self.window_count {
            if let Some(win) = &self.windows[i] {
                let tab_w = 120usize.min(self.width.saturating_sub(tab_x) - 4);
                if tab_w < 40 { break; }
                let tab = Rect {
                    x: tab_x,
                    y: self.height - self.taskbar_height + 4,
                    w: tab_w,
                    h: self.taskbar_height - 8,
                };
                gui::draw_rect(fb, &tab, Color::DARKGRAY);
                let mut cx = tab.x + 4;
                for byte in win.title.bytes() {
                    if cx + 6 > tab.x + tab.w { break; }
                    draw_char(fb, cx, tab.y + 4, byte as char, Color::WHITE);
                    cx += 8;
                }
                tab_x += tab_w + 4;
            }
        }

        // Title
        let title = b"retro_os v1.1.0 - graphical desktop";
        let mut cx = 10;
        for &byte in title.iter() {
            if cx + 8 > self.width { break; }
            draw_char(fb, cx, 4, byte as char, Color::WHITE);
            cx += 8;
        }
    }
}

fn draw_char(fb: &mut Framebuffer, x: usize, y: usize, ch: char, color: Color) {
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
                gui::draw_pixel(fb, x + col as usize, y + row, color);
            }
        }
    }
}
