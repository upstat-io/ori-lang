//! The first twenty terms of a sequence that holds every positive fraction once, the place of 83116/51639 in it, and the
//! ten millionth term, whose place is then found again from the fraction alone.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, space};

fn show(numerator: u64, denominator: u64) {
    number(numerator);
    put(b'/');
    number(denominator);
    space();
}

/// The quotients of Euclid's algorithm are the lengths of the runs of ones and zeros in the place, from the last bit on.
fn place(mut numerator: u64, mut denominator: u64) -> u64 {
    let mut place = 0;
    let mut bits = 0;
    let mut ones = true;
    loop {
        let mut run = numerator / denominator;
        let rest = numerator % denominator;
        // The highest bit is a one. If the runs would end with zeros, the last of them is cut short by one place.
        let is_last = rest == 0;
        if is_last && !ones {
            run -= 1;
        }
        if ones {
            place |= ((1 << run) - 1) << bits;
        }
        bits += run;
        if is_last {
            return if ones { place } else { place | 1 << bits };
        }
        numerator = denominator;
        denominator = rest;
        ones = !ones;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut numerator = 1;
    let mut denominator = 1;
    let mut index = 1;
    while index < 10_000_000 {
        if index <= 20 {
            show(numerator, denominator);
        }
        let next = (2 * (numerator / denominator) + 1) * denominator - numerator;
        numerator = denominator;
        denominator = next;
        index += 1;
    }
    line();
    number(place(83116, 51639));
    line();
    show(numerator, denominator);
    number(place(numerator, denominator));
    line();
    0
}
