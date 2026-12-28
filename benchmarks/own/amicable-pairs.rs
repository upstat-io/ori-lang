//! The pairs of numbers below 20,000 of which each is the sum of the other's proper divisors. No such sum is above
//! 65,535 there, so 16 bits are enough.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

fn proper_divisor_sum(of: u16) -> u16 {
    let mut sum = 0;
    let mut divisor = 1;
    while divisor <= of / 2 {
        if of % divisor == 0 {
            sum += divisor;
        }
        divisor += 1;
    }
    sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut smaller = 1;
    while smaller < 20_000 {
        let larger = proper_divisor_sum(smaller);
        if larger > smaller && larger < 20_000 && proper_divisor_sum(larger) == smaller {
            number(smaller as u64);
            space();
            number(larger as u64);
            line();
        }
        smaller += 1;
    }
    0
}
