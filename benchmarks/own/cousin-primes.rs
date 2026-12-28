//! All pairs of primes below 1,000 that are four apart, and how many there are.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, say};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut first = 3;
    while first + 4 < 1000 {
        if is_prime(first) && is_prime(first + 4) {
            say!('(');
            number(first);
            say!(',' ' ');
            number(first + 4);
            say!(')');
            found += 1;
            if found % 8 == 0 {
                line();
            } else {
                say!(' ');
            }
        }
        first += 2;
    }
    line();
    number(found);
    line();
    0
}
