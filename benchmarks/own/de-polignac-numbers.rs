//! Odd numbers that are not the sum of a power of two and a prime: the first fifty, the thousandth and the ten
//! thousandth.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, right};

fn is_sum(value: u64) -> bool {
    let mut power = 1;
    while power < value {
        if is_prime(value - power) {
            return true;
        }
        power *= 2;
    }
    false
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut value = 1;
    loop {
        if !is_sum(value) {
            found += 1;
            if found <= 50 {
                right(value, 5);
                if found % 10 == 0 {
                    line();
                }
            } else if found == 1000 || found == 10_000 {
                number(value);
                line();
                if found == 10_000 {
                    return 0;
                }
            }
        }
        value += 2;
    }
}
