//! What a minus sign does before a power, depending on whether it belongs to the base: for -5 and 5, and the powers 2
//! and 3.
#![no_std]
#![no_main]

mod shared;

use shared::{line, say, signed};

fn power(base: i64, exponent: u32) -> i64 {
    if exponent == 0 { 1 } else { base * power(base, exponent - 1) }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut x = -5;
    while x <= 5 {
        let mut p = 2;
        while p <= 3 {
            say!('x' '=');
            signed(x);
            say!(' ' 'p' '=');
            signed(p as i64);
            say!(':' ' ' '-' 'x' '^' 'p' ' ');
            signed(-power(x, p));
            say!(',' ' ' '-' '(' 'x' ')' '^' 'p' ' ');
            signed(-(power(x, p)));
            say!(',' ' ' '(' '-' 'x' ')' '^' 'p' ' ');
            signed(power(-x, p));
            say!(',' ' ' '-' '(' 'x' '^' 'p' ')' ' ');
            signed(-(power(x, p)));
            line();
            p += 1;
        }
        x += 10;
    }
    0
}
