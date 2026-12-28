//! The first nineteen primes that stay primes however their digits are turned around in a circle. Of the numbers that
//! can be turned into each other only the smallest counts.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{digits, is_prime, power};
use shared::{line, number, space};

fn is_circular(value: u64) -> bool {
    let highest = power(10, digits(value, 10) - 1);
    let mut turned = value;
    loop {
        if turned < value || !is_prime(turned) {
            return false;
        }
        turned = turned / 10 + turned % 10 * highest;
        if turned == value {
            return true;
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut candidate = 1;
    while found < 19 {
        candidate += 1;
        if is_circular(candidate) {
            number(candidate);
            space();
            found += 1;
        }
    }
    line();
    0
}
