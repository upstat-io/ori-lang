//! Fractions as continued fractions: the whole part, then that of one over the rest, and so on until nothing is left.
//! Whole parts are rounded down, so that only the first of them can be negative.
#![no_std]
#![no_main]

mod shared;

use shared::{line, say, signed, space};

fn floor_quotient(a: i64, b: i64) -> i64 {
    let quotient = a / b;
    if a % b != 0 && (a < 0) != (b < 0) { quotient - 1 } else { quotient }
}

fn show(mut numerator: i64, mut denominator: i64) {
    signed(numerator);
    say!('/');
    signed(denominator);
    say!(':');
    while denominator != 0 {
        let whole = floor_quotient(numerator, denominator);
        space();
        signed(whole);
        let rest = numerator - whole * denominator;
        numerator = denominator;
        denominator = rest;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(1, 2);
    show(3, 1);
    show(23, 8);
    show(13, 11);
    show(22, 7);
    show(-151, 77);
    show(14_142, 10_000);
    show(141_421, 100_000);
    show(1_414_214, 1_000_000);
    show(14_142_136, 10_000_000);
    show(31, 10);
    show(314, 100);
    show(3142, 1000);
    show(31_428, 10_000);
    show(314_285, 100_000);
    show(3_142_857, 1_000_000);
    show(31_428_571, 10_000_000);
    show(314_285_714, 100_000_000);
    show(3_141_592_653_589_793, 1_000_000_000_000_000);
    0
}
