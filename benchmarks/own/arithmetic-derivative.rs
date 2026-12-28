//! The arithmetic derivatives of the numbers from -99 to 100, and those of the powers of ten, divided by seven, as far as
//! 64 bits reach.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{power, smallest_factor};
use shared::{line, number, say, signed, space};

/// The product rule, applied to all prime factors at once: each adds what is left of the number without it.
fn derivative(value: u64) -> u64 {
    let mut sum = 0;
    let mut left = value;
    while left > 1 {
        let factor = smallest_factor(left);
        sum += value / factor;
        left /= factor;
    }
    sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut value: i64 = -99;
    while value <= 100 {
        signed(if value < 0 { -(derivative(-value as u64) as i64) } else { derivative(value as u64) as i64 });
        if value % 10 == 0 {
            line();
        } else {
            space();
        }
        value += 1;
    }
    let mut exponent = 1;
    while exponent <= 18 {
        say!('1' '0' '^');
        number(exponent);
        say!(':' ' ');
        number(derivative(power(10, exponent)) / 7);
        line();
        exponent += 1;
    }
    0
}
