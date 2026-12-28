//! Sequences that begin with 1 and a given number, and go on with the smallest number that has not come up and has a
//! divisor in common with the last one. Shows ten terms for five beginnings, and from where on two of them agree. The
//! numbers that have come up are bits of two words.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::greatest_common_divisor;
use shared::{line, number, say, space};

fn holds(low: u64, high: u64, value: u64) -> bool {
    if value < 64 { low >> value & 1 == 1 } else { high >> (value - 64) & 1 == 1 }
}

fn with(word: u64, first: u64, value: u64) -> u64 {
    if value >= first && value < first + 64 { word | 1 << (value - first) } else { word }
}

fn next(low: u64, high: u64, last: u64) -> u64 {
    let mut value = 2;
    while holds(low, high, value) || greatest_common_divisor(value, last) == 1 {
        value += 1;
    }
    value
}

fn show(start: u64) {
    say!('E' 'K' 'G' '(');
    number(start);
    say!(')' ':' ' ' '1' ' ');
    let mut low = with(0b10, 0, start);
    let mut high = with(0, 64, start);
    let mut last = start;
    let mut terms = 2;
    number(last);
    while terms < 10 {
        last = next(low, high, last);
        low = with(low, 0, last);
        high = with(high, 64, last);
        space();
        number(last);
        terms += 1;
    }
    line();
}

/// The first term from which on two sequences are the same: both have the same last number, and the same numbers before.
fn convergence(a: u64, b: u64) -> u64 {
    let mut low_a = with(0b10, 0, a);
    let mut high_a = with(0, 64, a);
    let mut last_a = a;
    let mut low_b = with(0b10, 0, b);
    let mut high_b = with(0, 64, b);
    let mut last_b = b;
    let mut terms = 2;
    while last_a != last_b || low_a != low_b || high_a != high_b {
        last_a = next(low_a, high_a, last_a);
        low_a = with(low_a, 0, last_a);
        high_a = with(high_a, 64, last_a);
        last_b = next(low_b, high_b, last_b);
        low_b = with(low_b, 0, last_b);
        high_b = with(high_b, 64, last_b);
        terms += 1;
    }
    terms
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(2);
    show(5);
    show(7);
    show(9);
    show(10);
    number(convergence(5, 7));
    line();
    0
}
