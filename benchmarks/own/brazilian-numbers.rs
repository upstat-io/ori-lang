//! Numbers whose digits are all the same in some base between 2 and two less than the number: the first twenty, the
//! first twenty odd ones, the first twenty primes, and the 10,000th.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, space};

fn has_equal_digits(mut value: u64, base: u64) -> bool {
    let last = value % base;
    loop {
        value /= base;
        if value == 0 {
            return true;
        }
        if value % base != last {
            return false;
        }
    }
}

fn is_brazilian(value: u64) -> bool {
    let mut base = 2;
    while base + 1 < value {
        if has_equal_digits(value, base) {
            return true;
        }
        base += 1;
    }
    false
}

/// Writes the first twenty Brazilian numbers in steps of this size, or only the primes among them.
fn first_twenty(start: u64, step: u64, primes_only: bool) {
    let mut found = 0;
    let mut candidate = start;
    while found < 20 {
        if (!primes_only || is_prime(candidate)) && is_brazilian(candidate) {
            number(candidate);
            space();
            found += 1;
        }
        candidate += step;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    first_twenty(1, 1, false);
    first_twenty(1, 2, false);
    first_twenty(1, 2, true);
    let mut left = 10_000;
    let mut candidate = 0;
    while left > 0 {
        candidate += 1;
        left -= is_brazilian(candidate) as i32;
    }
    number(candidate);
    line();
    0
}
