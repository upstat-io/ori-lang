//! Primes below 15,000 that begin with 2 and of which each is the next one that is a cube away from the one before it.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, space};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut prime = 2;
    let mut found = 0;
    'primes: loop {
        number(prime);
        space();
        found += 1;
        let mut root = 1;
        loop {
            let next = prime + root * root * root;
            if next >= 15_000 {
                break 'primes;
            }
            if is_prime(next) {
                prime = next;
                break;
            }
            root += 1;
        }
    }
    line();
    number(found);
    line();
    0
}
