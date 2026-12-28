//! All powers of the numbers from 2 to 5 with exponents from 2 to 5, in order and each only once.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::power;
use shared::{line, number, space};

/// The smallest of them above a number, or zero if there is none.
fn next_above(value: u64) -> u64 {
    let mut next = 0;
    let mut base = 2;
    while base <= 5 {
        let mut exponent = 2;
        while exponent <= 5 {
            let power = power(base, exponent);
            if power > value && (next == 0 || power < next) {
                next = power;
            }
            exponent += 1;
        }
        base += 1;
    }
    next
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut value = next_above(0);
    while value > 0 {
        number(value);
        space();
        value = next_above(value);
    }
    line();
    0
}
