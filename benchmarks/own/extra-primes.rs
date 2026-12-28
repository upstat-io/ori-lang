//! Primes below 10,000 whose digits are all primes, as is their sum, and how many there are below ten million.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, space};

/// The digit that comes after this one among the digits that are primes.
fn next_digit(digit: u64) -> u64 {
    if digit == 2 {
        3
    } else if digit == 3 {
        5
    } else {
        digit + 2
    }
}

/// Puts more digits behind a number and counts what fits.
fn extend(value: u64, sum: u64, left: u32) -> u64 {
    if left == 0 {
        if !is_prime(sum) || !is_prime(value) {
            return 0;
        }
        if value < 10_000 {
            number(value);
            space();
        }
        return 1;
    }
    let mut found = 0;
    let mut digit = 2;
    while digit <= 7 {
        found += extend(value * 10 + digit, sum + digit, left - 1);
        digit = next_digit(digit);
    }
    found
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut length = 1;
    while length <= 7 {
        found += extend(0, 0, length);
        length += 1;
    }
    line();
    number(found);
    line();
    0
}
