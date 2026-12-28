//! The primes below 500 whose digits add up to a prime, and how many there are below a million.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{digit_sum, is_prime};
use shared::{line, number, space};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut candidate = 0;
    while candidate < 1_000_000 {
        // The digit sum is the smaller number, so it is the cheaper one to test.
        if is_prime(digit_sum(candidate, 10)) && is_prime(candidate) {
            found += 1;
            if candidate < 500 {
                number(candidate);
                space();
            }
        }
        candidate += 1;
        if candidate == 500 {
            line();
            number(found);
            line();
        }
    }
    number(found);
    line();
    0
}
