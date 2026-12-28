//! Numbers in base 2, without zeros before the first one.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put};

fn show(value: u16) {
    let mut place = 15;
    while place > 0 && value >> place == 0 {
        place -= 1;
    }
    loop {
        put(b'0' + (value >> place & 1) as u8);
        if place == 0 {
            break;
        }
        place -= 1;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(5);
    show(50);
    show(9000);
    show(0);
    show(65535);
    0
}
