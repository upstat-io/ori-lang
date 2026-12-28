//! Writes numbers as 1/a + 1/(a*b) + 1/(a*b*c) and so on, with the smallest whole numbers a, b and c that fit, and makes
//! the number from them again. The numbers are fractions whose denominator is a power of ten.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, space};

/// Takes one term off, goes on with what is left, and puts it together again on the way back.
fn expand(numerator: u64, denominator: u64, terms: u32) -> u64 {
    if numerator == 0 {
        return 0;
    }
    let term = (denominator - 1) / numerator + 1;
    if terms < 15 {
        number(term);
        space();
    }
    // The sum is (1 + rest) / term, so the rest is the sum times the term less one.
    let rest = expand(term * numerator - denominator, denominator, terms + 1);
    (rest + denominator) / term
}

fn show(numerator: u64, denominator: u64) {
    let back = expand(numerator, denominator, 0);
    line();
    number(back / denominator);
    put(b'.');
    let mut rest = back % denominator;
    let mut place = denominator / 10;
    while place > 0 {
        put(b'0' + (rest / place) as u8);
        rest %= place;
        place /= 10;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(314_159_265_358_979, 100_000_000_000_000);
    show(271_828_182_845_904, 100_000_000_000_000);
    show(1_414_213_562_373_095, 1_000_000_000_000_000);
    show(175, 100);
    0
}
