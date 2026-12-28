//! Three numbers with two powers between them, in the two orders in which they can be taken. Rust has no operator for
//! powers, so the calls show the order.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::power;
use shared::{line, number, say};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    say!('(' '5' '^' '3' ')' '^' '2' ' ' '=' ' ');
    number(power(power(5, 3), 2));
    line();
    say!('5' '^' '(' '3' '^' '2' ')' ' ' '=' ' ');
    number(power(5, power(3, 2)));
    line();
    0
}
