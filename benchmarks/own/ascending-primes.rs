//! All primes whose digits rise from left to right. No digit comes twice, so there are only 511 numbers to test.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, space};

/// Adds digits to a number until it has them all, and writes it if it is a prime. Gives the number of primes.
fn extend(prefix: u64, digits: u32) -> u32 {
    if digits == 0 {
        if !is_prime(prefix) {
            return 0;
        }
        number(prefix);
        space();
        return 1;
    }
    let mut found = 0;
    let mut digit = prefix % 10 + 1;
    while digit <= 9 {
        found += extend(prefix * 10 + digit, digits - 1);
        digit += 1;
    }
    found
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut digits = 1;
    while digits <= 9 {
        found += extend(0, digits);
        digits += 1;
    }
    line();
    number(found as u64);
    line();
    0
}
