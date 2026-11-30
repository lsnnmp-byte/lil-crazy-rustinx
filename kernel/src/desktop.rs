//! Desktop shell: background, taskbar, start button, window list.

use crate::vesa::Framebuffer;
use crate::gui::{self, Color, Rect, Window};

pub struct Desktop {
    pub width: usize,
    pub height: usize,
    pub windows: Vec<Window>,
    pub taskbar_height: usize,
}

impl Desktop {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            width: w,
            height: h,
            windows: Vec::new(),
            taskbar_height: 30,
        }
    }

    pub fn add_window(&mut self, win: Window) {
        self.windows.push(win);
    }

    pub fn draw(&self, fb: &mut Framebuffer) {
        // Desktop background (gradient-ish blue)
        gui::draw_rect(fb, &Rect { x: 0, y: 0, w: self.width, h: self.height - self.taskbar_height },
                       Color(0x00_20_40_80));

        // Draw windows
        for win in &self.windows {
            win.draw(fb);
        }

        // Taskbar
        let tb = Rect { x: 0, y: self.height - self.taskbar_height,
                        w: self.width, h: self.taskbar_height };
        gui::draw_rect(fb, &tb, Color::GRAY);

        // Start button
        let start = Rect { x: 4, y: self.height - self.taskbar_height + 4,
                           w: 70, h: self.taskbar_height - 8 };
        gui::draw_rect(fb, &start, Color::BLUE);
        let mut cx = start.x + 6;
        for byte in b"START" {
            gui::draw_char(fb, cx, start.y + 4, *byte as char, Color::WHITE);
            cx += 8;
        }

        // Window tabs on taskbar
        let mut tab_x = 80;
        for win in &self.windows {
            let tab_w = 120;
            let tab = Rect { x: tab_x, y: self.height - self.taskbar_height + 4,
                             w: tab_w.min(120), h: self.taskbar_height - 8 };
            gui::draw_rect(fb, &tab, Color::DARKGRAY);
            let mut cx = tab.x + 4;
            for byte in win.title.bytes() {
                if cx + 6 > tab.x + tab.w { break; }
                gui::draw_char(fb, cx, tab.y + 4, byte as char, Color::WHITE);
                cx += 8;
            }
            tab_x += tab_w + 4;
        }

        // Clock stub
        let clock_str = "retro_os";
        let mut cx = self.width - 80 - clock_str.len() * 8;
        for byte in clock_str.bytes() {
            gui::draw_char(fb, cx, self.height - self.taskbar_height + 8, byte as char, Color::WHITE);
            cx += 8;
        }
    }
}
