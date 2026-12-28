//! The Carmichael function, and how often it has to be applied until a number has become one: for the numbers up to 25,
//! and the smallest number for each count up to 13.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::greatest_common_divisor;
use shared::{line, right};

fn lambda(value: u64) -> u64 {
    let mut left = value;
    let mut result = 1;
    let mut factor = 2;
    while left > 1 {
        if factor * factor > left {
            factor = left;
        }
        if left % factor == 0 {
            let mut power = 1;
            while left % factor == 0 {
                left /= factor;
                power *= factor;
            }
            let mut part = power / factor * (factor - 1);
            if factor == 2 && power > 4 {
                part /= 2;
            }
            result = result / greatest_common_divisor(result, part) * part;
        }
        factor += 1;
    }
    result
}

fn rounds(value: u64) -> u64 {
    if value == 1 { 0 } else { 1 + rounds(lambda(value)) }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut value = 1;
    while value <= 25 {
        right(value, 2);
        right(lambda(value), 4);
        right(rounds(value), 4);
        line();
        value += 1;
    }
    let mut wanted = 1;
    value = 1;
    while wanted <= 13 {
        if rounds(value) == wanted {
            right(wanted, 2);
            right(value, 7);
            line();
            wanted += 1;
        }
        value += 1;
    }
    0
}
