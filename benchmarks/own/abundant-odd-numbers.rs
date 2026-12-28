//! Odd numbers whose proper divisors add up to more than the number, with that sum: the first 25, the 1000th, and the
//! first above a billion.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

fn proper_divisor_sum(odd: u32) -> u32 {
    let mut sum = 1;
    let mut divisor = 3;
    while divisor * divisor < odd {
        if odd % divisor == 0 {
            sum += divisor + odd / divisor;
        }
        divisor += 2;
    }
    if divisor * divisor == odd { sum + divisor } else { sum }
}

fn next_abundant(mut odd: u32) -> u32 {
    while proper_divisor_sum(odd) <= odd {
        odd += 2;
    }
    odd
}

fn show(value: u32) {
    number(value as u64);
    space();
    number(proper_divisor_sum(value) as u64);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut abundant = 1;
    while found < 1000 {
        abundant = next_abundant(abundant + 2);
        found += 1;
        if found <= 25 || found == 1000 {
            show(abundant);
        }
    }
    show(next_abundant(1_000_000_001));
    0
}
