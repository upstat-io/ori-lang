//! The numbers up to 500 that cannot be written in base 16 without a letter.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, right};

fn needs_letter(value: u16) -> bool {
    value > 0 && (value & 15 > 9 || needs_letter(value >> 4))
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut candidate = 0;
    while candidate <= 500 {
        if needs_letter(candidate) {
            right(candidate as u64, 4);
            found += 1;
            if found % 20 == 0 {
                line();
            }
        }
        candidate += 1;
    }
    line();
    number(found);
    line();
    0
}
