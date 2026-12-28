//! A table of the Ackermann function. Each step of its recursion waits for thousands of others.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

fn ackermann(m: u64, n: u64) -> u64 {
    if m == 0 {
        n + 1
    } else if n == 0 {
        ackermann(m - 1, 1)
    } else {
        ackermann(m - 1, ackermann(m, n - 1))
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut m = 0;
    while m < 4 {
        let mut n = 0;
        while n < 11 {
            number(ackermann(m, n));
            space();
            n += 1;
        }
        line();
        m += 1;
    }
    0
}
