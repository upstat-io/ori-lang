//! The first fourteen terms of a sequence that starts with 2 and in which every term is the smallest prime factor of
//! one more than the product of all terms before it. The product soon has more than 64 bits, so only what it leaves in a
//! division is worked out, from the terms themselves.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::smallest_factor;
use shared::{line, number};

/// Terms that are not there yet are given as 1. The divisor has to be below 2^32.
fn smallest_factor_after(
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    e: u64,
    f: u64,
    g: u64,
    h: u64,
    i: u64,
    j: u64,
    k: u64,
    l: u64,
    m: u64,
) -> u64 {
    let mut divisor = 3;
    loop {
        let mut rest = 1;
        macro_rules! multiply {
            ($($term:ident)+) => {
                $(rest = rest * ($term % divisor) % divisor;)+
            };
        }
        multiply!(a b c d e f g h i j k l m);
        if rest + 1 == divisor {
            return divisor;
        }
        divisor += 2;
    }
}

fn show(term: u64) -> u64 {
    number(term);
    line();
    term
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    // While the product fits into 64 bits, its successor can be taken apart as it is.
    let a = show(2);
    let b = show(smallest_factor(a + 1));
    let c = show(smallest_factor(a * b + 1));
    let d = show(smallest_factor(a * b * c + 1));
    let e = show(smallest_factor(a * b * c * d + 1));
    let f = show(smallest_factor(a * b * c * d * e + 1));
    let g = show(smallest_factor(a * b * c * d * e * f + 1));
    let h = show(smallest_factor(a * b * c * d * e * f * g + 1));
    let i = show(smallest_factor(a * b * c * d * e * f * g * h + 1));
    let j = show(smallest_factor_after(a, b, c, d, e, f, g, h, i, 1, 1, 1, 1));
    let k = show(smallest_factor_after(a, b, c, d, e, f, g, h, i, j, 1, 1, 1));
    let l = show(smallest_factor_after(a, b, c, d, e, f, g, h, i, j, k, 1, 1));
    let m = show(smallest_factor_after(a, b, c, d, e, f, g, h, i, j, k, l, 1));
    show(smallest_factor_after(a, b, c, d, e, f, g, h, i, j, k, l, m));
    0
}
