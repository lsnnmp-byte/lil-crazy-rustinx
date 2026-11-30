//! VGA text-mode driver (0xB8000). 80x25, color attributes.

use volatile::Volatile; // we avoid external deps; implement a tiny wrapper below.

/// A tiny volatile wrapper so we don't need the `volatile` crate.
#[repr(transparent)]
struct VolatileCell<T> {
    value: core::cell::UnsafeCell<T>,
}

impl<T> VolatileCell<T> {
    const fn new(value: T) -> Self {
        VolatileCell {
            value: core::cell::UnsafeCell::new(value),
        }
    }

    fn read(&self) -> T {
        unsafe { *self.value.get() }
    }

    fn write(&self, value: T) {
        unsafe { *self.value.get() = value; }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum Color {
    Black = 0,
    Blue = 1,
    Green = 2,
    Cyan = 3,
    Red = 4,
    Magenta = 5,
    Brown = 6,
    LightGray = 7,
    DarkGray = 8,
    LightBlue = 9,
    LightGreen = 10,
    LightCyan = 11,
    LightRed = 12,
    Pink = 13,
    Yellow = 14,
    White = 15,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
struct ColorCode(u8);

impl ColorCode {
    const fn new(foreground: Color, background: Color) -> Self {
        ColorCode((background as u8) << 4 | (foreground as u8))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
struct ScreenChar {
    ascii: u8,
    color: ColorCode,
}

const BUFFER_HEIGHT: usize = 25;
const BUFFER_WIDTH: usize = 80;

struct Buffer {
    chars: [[VolatileCell<ScreenChar>; BUFFER_WIDTH]; BUFFER_HEIGHT],
}

pub struct Writer {
    column: usize,
    color: ColorCode,
    buffer: &'static mut Buffer,
}

impl Writer {
    pub fn new() -> Self {
        Self {
            column: 0,
            color: ColorCode::new(Color::LightGray, Color::Black),
            buffer: unsafe { &mut *(0xB8000 as *mut Buffer) },
        }
    }

    pub fn clear(&mut self) {
        let blank = ScreenChar {
            ascii: b' ',
            color: self.color,
        };
        for row in &mut self.buffer.chars {
            for col in row {
                col.write(blank);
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
                let row = 0; // simplest: keep writing on line 0 for this skeleton
                self.buffer.chars[row][self.column].write(ScreenChar {
                    ascii: byte,
                    color: self.color,
                });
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

impl core::fmt::Write for Writer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        self.write_str(s);
        Ok(())
    }
}
