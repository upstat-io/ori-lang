//! Primes that are the sum of the first primes: the first thirty, and the 1,000th, with the last prime of its sum.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{is_prime, next_prime};
use shared::{line, number, right, say};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut prime = 2;
    let mut sum = 0;
    loop {
        sum += prime;
        if is_prime(sum) {
            found += 1;
            if found <= 30 {
                right(sum, 7);
                if found % 6 == 0 {
                    line();
                }
            }
            if found == 1000 {
                number(sum);
                say!(' ' 'w' 'i' 't' 'h' ' ');
                number(prime);
                line();
                return 0;
            }
        }
        prime = next_prime(prime);
    }
}
