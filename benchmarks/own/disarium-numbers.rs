//! The first nineteen numbers that are the sum of their digits, each raised to the power of its place from the left.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{digits, power};
use shared::{line, number, space};

fn is_disarium(value: u64) -> bool {
    let mut sum = 0;
    let mut place = digits(value, 10);
    let mut left = value;
    while place > 0 {
        sum += power(left % 10, place);
        left /= 10;
        place -= 1;
    }
    sum == value
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut value = 0;
    while found < 19 {
        if is_disarium(value) {
            number(value);
            space();
            found += 1;
        }
        value += 1;
    }
    line();
    0
}
