//! Counts in octal from zero to the largest number that fits into 16 bits.
#![no_std]
#![no_main]

mod shared;

use shared::{in_base, line};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut count: u16 = 0;
    loop {
        in_base(count as u64, 8);
        line();
        if count == 0xffff {
            break;
        }
        count += 1;
    }
    0
}
