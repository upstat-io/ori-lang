//! The number e with 17 decimals, from 1 + 1/1 (1 + 1/2 (1 + 1/3 (...))), in whole units of 10^-18.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put};

/// Writes a number of units with a point after the whole part, without the last decimal, which is not certain.
fn show(units: u64, one: u64) {
    number(units / one);
    put(b'.');
    let mut rest = units % one;
    let mut place = one / 10;
    while place > 1 {
        put(b'0' + (rest / place) as u8);
        rest %= place;
        place /= 10;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let one = 1_000_000_000_000_000_000;
    let mut value = one;
    // The first term to be left out is below one unit, since 20! is more than 10^18.
    let mut divisor = 20;
    while divisor > 0 {
        value = one + value / divisor;
        divisor -= 1;
    }
    show(value, one);
    0
}
