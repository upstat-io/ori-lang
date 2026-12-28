//! The product of the numbers from 1 to 10, which a macro writes out in full, so that a compiler can work it out.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number};

macro_rules! product {
    ($($factor:literal)+) => {
        1 $(* $factor)+
    };
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    number(product!(1 2 3 4 5 6 7 8 9 10));
    line();
    0
}
