//! The root of two, e and pi from their continued fractions, worked out from the far end on, with ten decimals.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put};

/// The numbers in front, and those above the fraction lines, of the three fractions.
fn whole(which: u32, n: u64) -> u64 {
    if which == 0 {
        if n == 0 { 1 } else { 2 }
    } else if which == 1 {
        if n == 0 { 2 } else { n }
    } else if n == 0 {
        3
    } else {
        6
    }
}

fn above(which: u32, n: u64) -> u64 {
    if which == 0 || n == 1 {
        1
    } else if which == 1 {
        n - 1
    } else {
        (2 * n - 1) * (2 * n - 1)
    }
}

/// A number divided by one that is held in units of 10^-12, in such units again: digit by digit, since what has to be
/// divided would not fit into 64 bits.
fn quotient(number: u64, units: u64) -> u64 {
    let mut rest = number * 1_000_000_000_000 % units;
    let mut result = number * 1_000_000_000_000 / units;
    let mut places = 0;
    while places < 12 {
        rest *= 10;
        result = result * 10 + rest / units;
        rest %= units;
        places += 1;
    }
    result
}

/// `rest` is what stands for the part of the fraction that is cut off.
fn show(which: u32, terms: u64, rest: u64) {
    let one = 1_000_000_000_000;
    let mut value = rest * one;
    let mut n = terms;
    while n > 0 {
        value = whole(which, n - 1) * one + quotient(above(which, n), value);
        n -= 1;
    }
    let rounded = value + 50;
    number(rounded / one);
    put(b'.');
    let mut place = one / 10;
    while place >= 100 {
        put(b'0' + (rounded / place % 10) as u8);
        place /= 10;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(0, 1000, 2);
    show(1, 1000, 1000);
    // This one comes closer only slowly. From its n-th term on it is about 2n + 2, which helps.
    show(2, 1000, 2002);
    0
}
