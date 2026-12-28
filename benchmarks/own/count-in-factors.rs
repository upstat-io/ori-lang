//! Counts up to 20,000 and writes each number as a product of primes.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::smallest_factor;
use shared::{line, number, say};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut value = 1;
    while value <= 20_000 {
        number(value);
        say!(' ' '=' ' ');
        let mut left = value;
        loop {
            let factor = smallest_factor(left);
            number(factor);
            left /= factor;
            if left == 1 {
                break;
            }
            say!('x');
        }
        line();
        value += 1;
    }
    0
}
