//! The first ten numbers that are a product of k primes, for k from 1 to 5, and how many there are below 200,000.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say, space};

fn is_almost_prime(value: u32, primes: u32) -> bool {
    let mut left = value;
    let mut found = 0;
    let mut factor = 2;
    while found < primes && factor * factor <= left {
        while left % factor == 0 {
            left /= factor;
            found += 1;
        }
        factor += 1;
    }
    if left > 1 {
        found += 1;
    }
    found == primes
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut primes = 1;
    while primes <= 5 {
        say!('k' '=');
        number(primes as u64);
        say!(':');
        let mut found = 0;
        let mut candidate = 2;
        while candidate < 200_000 {
            if is_almost_prime(candidate, primes) {
                if found < 10 {
                    space();
                    number(candidate as u64);
                }
                found += 1;
            }
            candidate += 1;
        }
        say!(' ' 'o' 'f' ' ');
        number(found);
        line();
        primes += 1;
    }
    0
}
