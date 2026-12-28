//! Numbers that are no primes and have no divisor in common with the sum of their divisors: the first fifty, and the
//! first fifteen times that three of them follow each other.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{divisor_sum, greatest_common_divisor};
use shared::{line, number, right, say};

fn is_duffinian(value: u64) -> bool {
    let sum = divisor_sum(value);
    sum > value + 1 && greatest_common_divisor(value, sum) == 1
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut value = 1;
    while found < 50 {
        if is_duffinian(value) {
            right(value, 4);
            found += 1;
            if found % 10 == 0 {
                line();
            }
        }
        value += 1;
    }
    let mut in_a_row = 0;
    found = 0;
    value = 1;
    while found < 15 {
        in_a_row = if is_duffinian(value) { in_a_row + 1 } else { 0 };
        if in_a_row >= 3 {
            say!('(');
            number(value - 2);
            say!(' ');
            number(value - 1);
            say!(' ');
            number(value);
            say!(')');
            found += 1;
            if found % 5 == 0 {
                line();
            } else {
                say!(' ');
            }
        }
        value += 1;
    }
    0
}
