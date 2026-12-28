//! Primes that read backwards are another prime: the first twenty, those between 7,700 and 8,000, and the 10,000th.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{is_prime, reversed};
use shared::{line, number, space};

fn is_emirp(value: u64) -> bool {
    let reversed = reversed(value, 10);
    // Most numbers are no primes from one side already, and the smaller of both is quicker to look at.
    value != reversed
        && is_prime(if reversed < value { reversed } else { value })
        && is_prime(value)
        && is_prime(reversed)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut value = 13;
    loop {
        if is_emirp(value) {
            found += 1;
            if found <= 20 {
                number(value);
                space();
            }
            if found == 20 {
                line();
            }
            if value > 7700 && value < 8000 {
                number(value);
                space();
            }
            if found == 10_000 {
                line();
                number(value);
                line();
                return 0;
            }
        }
        value += 2;
    }
}
