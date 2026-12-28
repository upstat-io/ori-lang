//! The number that stands for a character, and the character for a number, for ASCII and beyond it.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, space};

/// Writes a character as the one to four bytes it has in UTF-8.
fn write(character: char) {
    let code = character as u32;
    if code < 0x80 {
        put(code as u8);
    } else if code < 0x800 {
        put((code >> 6 | 0xc0) as u8);
        put((code & 63 | 0x80) as u8);
    } else if code < 0x1_0000 {
        put((code >> 12 | 0xe0) as u8);
        put((code >> 6 & 63 | 0x80) as u8);
        put((code & 63 | 0x80) as u8);
    } else {
        put((code >> 18 | 0xf0) as u8);
        put((code >> 12 & 63 | 0x80) as u8);
        put((code >> 6 & 63 | 0x80) as u8);
        put((code & 63 | 0x80) as u8);
    }
}

fn report(character: char) {
    write(character);
    space();
    number(character as u64);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report('a');
    report('\u{3c0}');
    report('\u{20ac}');
    report('\u{1d11e}');
    let mut code = 97_u8;
    while code <= 122 {
        write(code as char);
        code += 1;
    }
    line();
    0
}
