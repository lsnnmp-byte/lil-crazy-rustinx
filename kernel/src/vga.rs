//! VGA text-mode driver (0xB8000). 80x25, color attributes.
pub struct Writer {
    column: usize,
    color: u8,
}

const BUFFER_WIDTH: usize = 80;
const BUFFER_HEIGHT: usize = 25;

impl Writer {
    pub fn new() -> Self {
        Self { column: 0, color: 0x0F } // light gray on black
    }

    pub fn clear(&mut self) {
        unsafe {
            let buf = 0xB8000 as *mut u16;
            for i in 0..(BUFFER_WIDTH * BUFFER_HEIGHT) {
                buf.add(i).write(0x0F20); // space with light gray attr
            }
        }
        self.column = 0;
    }

    pub fn write_str(&mut self, s: &str) {
        for byte in s.bytes() {
            self.write_byte(byte);
        }
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.new_line(),
            byte => {
                if self.column >= BUFFER_WIDTH {
                    self.new_line();
                }
                unsafe {
                    let buf = 0xB8000 as *mut u16;
                    let idx = self.column;
                    buf.add(idx).write(((self.color as u16) << 8) | byte as u16);
                }
                self.column += 1;
            }
        }
    }

    pub fn write_u64(&mut self, mut value: u64) {
        if value == 0 {
            self.write_byte(b'0');
            return;
        }
        let mut digits = [0u8; 20];
        let mut i = 0;
        while value > 0 {
            digits[i] = b'0' + (value % 10) as u8;
            value /= 10;
            i += 1;
        }
        while i > 0 {
            i -= 1;
            self.write_byte(digits[i]);
        }
    }

    fn new_line(&mut self) {
        self.column = 0;
    }
}

pub const COLOR_BLACK: u8 = 0x00;
pub const COLOR_BLUE: u8 = 0x01;
pub const COLOR_GREEN: u8 = 0x02;
pub const COLOR_CYAN: u8 = 0x03;
pub const COLOR_RED: u8 = 0x04;
pub const COLOR_MAGENTA: u8 = 0x05;
pub const COLOR_BROWN: u8 = 0x06;
pub const COLOR_LIGHT_GRAY: u8 = 0x07;
pub const COLOR_GRAY: u8 = 0x08;
pub const COLOR_DARK_GRAY: u8 = 0x08;
pub const COLOR_LIGHT_BLUE: u8 = 0x09;
pub const COLOR_LIGHT_GREEN: u8 = 0x0A;
pub const COLOR_LIGHT_CYAN: u8 = 0x0B;
pub const COLOR_LIGHT_RED: u8 = 0x0C;
pub const COLOR_PINK: u8 = 0x0D;
pub const COLOR_YELLOW: u8 = 0x0E;
pub const COLOR_WHITE: u8 = 0x0F;
