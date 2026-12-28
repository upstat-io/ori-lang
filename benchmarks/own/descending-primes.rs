//! All primes whose digits only fall, in order, and how many there are.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, right};

/// Adds `left` digits to a number, each smaller than the one before, and shows the primes. Gives how many there are,
/// counting from `found`.
fn extend(value: u64, last: u64, left: u32, mut found: u64) -> u64 {
    if left == 0 {
        if is_prime(value) {
            right(value, 9);
            found += 1;
            if found % 8 == 0 {
                line();
            }
        }
        return found;
    }
    let mut digit = 1;
    while digit < last {
        found = extend(value * 10 + digit, digit, left - 1, found);
        digit += 1;
    }
    found
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut length = 1;
    while length <= 9 {
        found = extend(0, 10, length, found);
        length += 1;
    }
    line();
    number(found);
    line();
    0
}
