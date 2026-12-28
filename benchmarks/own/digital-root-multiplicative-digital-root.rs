//! What is left when the digits of a number are multiplied until only one is left, and how often that takes, for four
//! numbers. Then the first five numbers for every digit that can be left.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, right, say, space};

fn product(mut value: u64) -> u64 {
    let mut product = 1;
    while value > 0 {
        product *= value % 10;
        value /= 10;
    }
    product
}

fn root(value: u64) -> u64 {
    if value < 10 { value } else { root(product(value)) }
}

fn rounds(value: u64) -> u64 {
    if value < 10 { 0 } else { 1 + rounds(product(value)) }
}

fn show(value: u64) {
    right(value, 6);
    space();
    number(rounds(value));
    space();
    number(root(value));
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(123_321);
    show(7_739);
    show(893);
    show(899_998);
    let mut wanted = 0;
    while wanted < 10 {
        number(wanted);
        say!(':' ' ');
        let mut found = 0;
        let mut value = 0;
        while found < 5 {
            if root(value) == wanted {
                number(value);
                space();
                found += 1;
            }
            value += 1;
        }
        line();
        wanted += 1;
    }
    0
}
