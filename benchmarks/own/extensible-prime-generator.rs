//! Primes one after the other without a limit but that of 64 bits: the first twenty, those between 100 and 150, how
//! many there are between 7,700 and 8,000, the 10,000th and the 100,000th.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::next_prime;
use shared::{line, number, space};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut prime = 2;
    let mut index = 1;
    while index <= 20 {
        number(prime);
        space();
        prime = next_prime(prime);
        index += 1;
    }
    line();
    prime = next_prime(100);
    while prime <= 150 {
        number(prime);
        space();
        prime = next_prime(prime);
    }
    line();
    let mut found = 0;
    prime = next_prime(7700);
    while prime <= 8000 {
        found += 1;
        prime = next_prime(prime);
    }
    number(found);
    line();
    prime = 2;
    index = 1;
    while index < 100_000 {
        if index == 10_000 {
            number(prime);
            line();
        }
        prime = next_prime(prime);
        index += 1;
    }
    number(prime);
    line();
    0
}
