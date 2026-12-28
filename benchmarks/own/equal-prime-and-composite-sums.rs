//! Numbers that are the sum of the first primes and also of the first numbers that are no primes, with how many it
//! takes of each.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{is_prime, next_prime};
use shared::{line, right};

fn next_composite(value: u64) -> u64 {
    let mut next = value + 1;
    while is_prime(next) {
        next += 1;
    }
    next
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut prime = 2;
    let mut composite = 4;
    let mut primes = 1;
    let mut composites = 1;
    let mut prime_sum = 2;
    let mut composite_sum = 4;
    let mut found = 0;
    while found < 7 {
        if prime_sum < composite_sum {
            prime = next_prime(prime);
            prime_sum += prime;
            primes += 1;
        } else {
            if prime_sum == composite_sum {
                right(prime_sum, 12);
                right(primes, 7);
                right(composites, 8);
                line();
                found += 1;
            }
            composite = next_composite(composite);
            composite_sum += composite;
            composites += 1;
        }
    }
    0
}
