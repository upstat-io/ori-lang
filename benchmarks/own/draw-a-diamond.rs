//! Draws cut diamonds of several sizes in characters: a flat top, a wider belt and a point below.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put};

fn repeat(character: u8, mut times: u32) {
    while times > 0 {
        put(character);
        times -= 1;
    }
}

fn draw(size: u32) {
    let crown = size / 2;
    let mut row = 0;
    // The upper part gets wider down to the belt.
    repeat(b' ', crown);
    repeat(b'_', 2 * size - 2 * crown);
    line();
    while row < crown {
        repeat(b' ', crown - row - 1);
        put(b'/');
        repeat(if row + 1 == crown { b'_' } else { b' ' }, 2 * (size - crown + row));
        put(b'\\');
        line();
        row += 1;
    }
    row = 0;
    while row < size {
        repeat(b' ', row);
        put(b'\\');
        repeat(b' ', 2 * (size - row - 1));
        put(b'/');
        line();
        row += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut size = 2;
    while size <= 10 {
        draw(size);
        size += 4;
    }
    0
}
