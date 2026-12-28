//! All groups of four primes below 1,000 that are two pairs of twins with four between them, and how many there are
//! below a million.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, space};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut first = 5;
    while first + 8 < 1_000_000 {
        if is_prime(first) && is_prime(first + 2) && is_prime(first + 6) && is_prime(first + 8) {
            if first + 8 < 1000 {
                number(first);
                space();
                number(first + 2);
                space();
                number(first + 6);
                space();
                number(first + 8);
                line();
            }
            found += 1;
        }
        // Of three numbers with a distance of two, one can always be divided by three.
        first += 6;
    }
    number(found);
    line();
    0
}
