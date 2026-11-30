//! Desktop shell for VGA text mode (sequential output).

use crate::vga::Writer;
use crate::gui::{self, Window};

const MAX_WINDOWS: usize = 8;

pub struct Desktop {
    pub width: usize,
    pub height: usize,
    pub windows: [Option<Window>; MAX_WINDOWS],
    pub window_count: usize,
}

impl Desktop {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            width: w,
            height: h,
            windows: [None; MAX_WINDOWS],
            window_count: 0,
        }
    }

    pub fn add_window(&mut self, win: Window) {
        if self.window_count < MAX_WINDOWS {
            self.windows[self.window_count] = Some(win);
            self.window_count += 1;
        }
    }

    pub fn draw(&self, wtr: &mut Writer) {
        // Taskbar
        for _ in 0..self.width.min(80) {
            wtr.write_byte(b'+');
        }
        wtr.write_byte(b'\n');
        wtr.write_byte(b'|');
        wtr.write_str(" START");
        for _ in 0..self.width.saturating_sub(8).saturating_sub(20) {
            wtr.write_byte(b' ');
        }
        wtr.write_str("retro_os desktop");
        for _ in 0..self.width.saturating_sub(40) {
            wtr.write_byte(b' ');
        }
        wtr.write_byte(b'|');
        wtr.write_byte(b'\n');
        for _ in 0..self.width.min(80) {
            wtr.write_byte(b'+');
        }
        wtr.write_byte(b'\n');
        wtr.write_byte(b'\n');

        // Windows
        for i in 0..self.window_count {
            if let Some(win) = &self.windows[i] {
                win.draw(wtr);
                wtr.write_byte(b'\n');
            }
        }

        wtr.write_str("  retro_os v0.2.0 - text-mode desktop - no .gitignore\n");
    }
}
