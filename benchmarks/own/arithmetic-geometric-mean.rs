//! The number that two numbers approach when they are replaced by half their sum and the root of their product again
//! and again: for 1 and one over the root of two, with eight decimals. Numbers are held in units of 10^-9.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::square_root;
use shared::{line, number, put, space};

/// The root of a product is found with all its digits, since the product of two numbers fits into 64 bits.
fn mean(mut a: u64, mut g: u64) -> u64 {
    while a > g + 1 {
        let next = (a + g + 1) / 2;
        g = square_root(a * g);
        a = next;
    }
    a
}

/// Leaves out the ninth decimal, which is not certain.
fn show(units: u64) {
    number(units / 1_000_000_000);
    put(b'.');
    let mut place = 100_000_000;
    while place > 1 {
        put(b'0' + (units / place % 10) as u8);
        place /= 10;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let one = 1_000_000_000;
    let root_of_half = square_root(one * one / 2);
    show(mean(one, root_of_half));
    line();
    // The perimeter of an ellipse and the time of a pendulum follow from such means. A table for the second number.
    let mut tenths = 1;
    while tenths <= 10 {
        show(mean(one, tenths * one / 10));
        space();
        tenths += 1;
    }
    line();
    0
}
