//! Primes that never leave a prime when a factorial below them is taken away: all below 2,500, and how many there are
//! below a million, with the last of them.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{is_prime, next_prime};
use shared::{line, number, right, space};

fn is_erdos_prime(prime: u64) -> bool {
    let mut factorial = 1;
    let mut factor = 1;
    while factorial < prime {
        if is_prime(prime - factorial) {
            return false;
        }
        factor += 1;
        factorial *= factor;
    }
    true
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut last = 0;
    let mut prime = 2;
    while prime < 1_000_000 {
        if is_erdos_prime(prime) {
            found += 1;
            last = prime;
            if prime < 2500 {
                right(prime, 5);
                if found % 10 == 0 {
                    line();
                }
            }
        }
        prime = next_prime(prime);
    }
    line();
    number(found);
    space();
    number(last);
    line();
    0
}
