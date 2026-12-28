//! The smallest m for which 6m + 1, 12m + 1 and 9m * 2^k + 1 for k from 1 to n - 2 are all primes, for n from 3 to 9,
//! with these primes. Their product is a Carmichael number.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, say};

fn factor(m: u64, index: u32) -> u64 {
    if index == 0 {
        6 * m + 1
    } else if index == 1 {
        12 * m + 1
    } else {
        (9 * m << (index - 1)) + 1
    }
}

fn fits(m: u64, factors: u32) -> bool {
    let mut index = 0;
    while index < factors {
        if !is_prime(factor(m, index)) {
            return false;
        }
        index += 1;
    }
    true
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut factors = 3;
    while factors <= 9 {
        let step = if factors > 4 { 1 << (factors - 4) } else { 1 };
        let mut m = step;
        while !fits(m, factors) {
            m += step;
        }
        say!('a' '(');
        number(factors as u64);
        say!(')' ' ' 'm' '=');
        number(m);
        say!(':');
        let mut index = 0;
        while index < factors {
            say!(' ');
            number(factor(m, index));
            index += 1;
        }
        line();
        factors += 1;
    }
    0
}
