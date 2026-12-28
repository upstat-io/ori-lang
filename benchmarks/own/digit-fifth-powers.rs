//! All numbers that are the sum of the fifth powers of their digits, and what they add up to. Six digits are enough,
//! since seven times nine to the fifth has only six.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::power;
use shared::{line, number, space};

fn sum_of_powers(mut value: u64) -> u64 {
    let mut sum = 0;
    while value > 0 {
        sum += power(value % 10, 5);
        value /= 10;
    }
    sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut sum = 0;
    let mut value = 10;
    while value < 1_000_000 {
        if sum_of_powers(value) == value {
            number(value);
            space();
            sum += value;
        }
        value += 1;
    }
    line();
    number(sum);
    line();
    0
}
