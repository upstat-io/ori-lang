//! The fractions that come ever closer to a number when its continued fraction is cut off later and later: for two
//! fractions, and the first ten of them for numbers of the form (b * sqrt(a) + m) / n.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::square_root;
use shared::{line, number, put, space};

fn show(numerator: u64, denominator: u64) {
    number(numerator);
    put(b'/');
    number(denominator);
    space();
}

fn of_fraction(mut numerator: u64, mut denominator: u64) {
    let mut p = 1;
    let mut p_before = 0;
    let mut q = 0;
    let mut q_before = 1;
    while denominator != 0 {
        let whole = numerator / denominator;
        let rest = numerator % denominator;
        let p_next = whole * p + p_before;
        let q_next = whole * q + q_before;
        show(p_next, q_next);
        p_before = p;
        p = p_next;
        q_before = q;
        q = q_next;
        numerator = denominator;
        denominator = rest;
    }
    line();
}

/// Every rest that comes up has the form (sqrt(square) + offset) / divisor again. Multiplying all three parts at the
/// start by the divisor makes sure that no division leaves a remainder.
fn of_root(a: u64, b: u64, m: u64, n: u64, count: u32) {
    let square = a * b * b * n * n;
    let mut offset = m * n;
    let mut divisor = n * n;
    let mut p = 1;
    let mut p_before = 0;
    let mut q = 0;
    let mut q_before = 1;
    let mut shown = 0;
    while shown < count {
        let whole = (square_root(square) + offset) / divisor;
        let p_next = whole * p + p_before;
        let q_next = whole * q + q_before;
        show(p_next, q_next);
        p_before = p;
        p = p_next;
        q_before = q;
        q = q_next;
        offset = whole * divisor - offset;
        divisor = (square - offset * offset) / divisor;
        shown += 1;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    of_fraction(415, 93);
    of_fraction(649, 200);
    of_root(2, 1, 0, 1, 10);
    of_root(5, 1, 0, 1, 10);
    of_root(5, 1, 1, 2, 10);
    of_root(7, 3, 2, 5, 10);
    0
}
