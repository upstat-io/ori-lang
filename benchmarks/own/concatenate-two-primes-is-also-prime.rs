//! All primes that are two primes below 100, written one after the other.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, right};

/// Whether cutting the number before its last digits, as many as `place` has zeros, leaves two such primes.
fn splits(value: u64, place: u64) -> bool {
    let first = value / place;
    let second = value % place;
    second >= place / 10 && first < 100 && is_prime(first) && is_prime(second)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut candidate = 10;
    while candidate < 10_000 {
        if (splits(candidate, 10) || splits(candidate, 100)) && is_prime(candidate) {
            right(candidate, 5);
            found += 1;
            if found % 16 == 0 {
                line();
            }
        }
        candidate += 1;
    }
    number(found);
    line();
    0
}
