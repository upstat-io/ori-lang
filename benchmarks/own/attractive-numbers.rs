//! Numbers for which the number of prime factors is itself a prime: those up to 120, and how many there are up to
//! 300,000.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{is_prime, smallest_factor};
use shared::{line, number, space};

fn prime_factors(mut value: u64) -> u64 {
    let mut count = 0;
    while value > 1 {
        value /= smallest_factor(value);
        count += 1;
    }
    count
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut candidate = 1;
    while candidate <= 300_000 {
        if is_prime(prime_factors(candidate)) {
            found += 1;
            if candidate <= 120 {
                number(candidate);
                space();
            }
        }
        candidate += 1;
    }
    line();
    number(found);
    line();
    0
}
