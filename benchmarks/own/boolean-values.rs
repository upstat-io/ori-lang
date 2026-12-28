//! What can be done with the two truth values. Nothing else can stand in for them in a condition, but they can be turned
//! into the numbers 0 and 1, and a comparison turns a number into a truth value.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say, space};

fn show(value: bool) {
    if value {
        say!('t' 'r' 'u' 'e' ' ');
    } else {
        say!('f' 'a' 'l' 's' 'e' ' ');
    }
}

fn combine(a: bool, b: bool) {
    show(a);
    show(b);
    show(!a);
    show(a & b);
    show(a | b);
    show(a ^ b);
    show(a && b);
    show(a || b);
    show(a == b);
    show(a != b);
    show(a < b);
    show(a <= b);
    show(a > b);
    show(a >= b);
    line();
}

/// Whether an odd number of the lowest eight bits is set, by an operator that changes a truth value in place.
fn parity(value: u8) -> bool {
    let mut odd = false;
    let mut left = value;
    while left != 0 {
        odd ^= left & 1 != 0;
        left >>= 1;
    }
    odd
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    combine(false, false);
    combine(false, true);
    combine(true, false);
    combine(true, true);
    number(false as u64);
    space();
    number(true as u64);
    line();
    show(parity(0b0110_1001));
    show(parity(0b0110_1011));
    line();
    0
}
