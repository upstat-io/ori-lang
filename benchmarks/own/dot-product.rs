//! The dot product of two vectors, and that of two long ones whose numbers a function gives.
#![no_std]
#![no_main]

mod shared;

use shared::{line, signed};

macro_rules! dot {
    ([$($a:expr),+] [$($b:expr),+]) => {
        0 $(+ $a * $b)+
    };
}

fn first(index: i32) -> i32 {
    index % 201 - 100
}

fn second(index: i32) -> i32 {
    index * 7 % 301 - 150
}

fn long_dot_product(length: i32) -> i64 {
    let mut sum = 0;
    let mut index = 0;
    while index < length {
        sum += first(index) as i64 * second(index) as i64;
        index += 1;
    }
    sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    signed(dot!([1, 3, -5] [4, -2, -1]));
    line();
    signed(long_dot_product(20_000_000));
    line();
    0
}
