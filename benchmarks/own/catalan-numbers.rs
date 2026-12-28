//! The first fifteen Catalan numbers, each worked out in three ways.
#![no_std]
#![no_main]

mod shared;

use shared::{line, right};

fn direct(n: u64) -> u64 {
    let mut binomial = 1;
    let mut k = 0;
    while k < n {
        binomial = binomial * (2 * n - k) / (k + 1);
        k += 1;
    }
    binomial / (n + 1)
}

fn as_sum(n: u64) -> u64 {
    if n == 0 {
        return 1;
    }
    let mut sum = 0;
    let mut i = 0;
    while i < n {
        sum += as_sum(i) * as_sum(n - 1 - i);
        i += 1;
    }
    sum
}

fn from_the_one_before(n: u64) -> u64 {
    if n == 0 { 1 } else { 2 * (2 * n - 1) * from_the_one_before(n - 1) / (n + 1) }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut n = 0;
    while n < 15 {
        right(n, 2);
        right(direct(n), 9);
        right(as_sum(n), 9);
        right(from_the_one_before(n), 9);
        line();
        n += 1;
    }
    0
}
