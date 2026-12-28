//! The first twenty numbers of the form n * 2^n + 1, and of the form n * 2^n - 1.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

fn cullen(n: u64) -> u64 {
    (n << n) + 1
}

fn woodall(n: u64) -> u64 {
    (n << n) - 1
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut n = 1;
    while n <= 20 {
        number(cullen(n));
        space();
        n += 1;
    }
    line();
    n = 1;
    while n <= 20 {
        number(woodall(n));
        space();
        n += 1;
    }
    line();
    0
}
