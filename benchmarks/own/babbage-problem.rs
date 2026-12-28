//! The smallest number whose square ends in the digits 269696.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut candidate: u64 = 1;
    // The last six digits of a number are what is left of it after a division by a million.
    let answer = loop {
        if candidate * candidate % 1_000_000 == 269_696 {
            break candidate;
        }
        candidate += 1;
    };
    number(answer);
    space();
    number(answer * answer);
    line();
    0
}
