//! Fibonacci numbers from a function that looks at its argument once and leaves the recursion to a function inside of
//! it, which nobody else can call.
#![no_std]
#![no_main]

mod shared;

use shared::{line, signed, space};

/// Gives -1 for a negative index, for which there is no number.
fn fibonacci(index: i32) -> i64 {
    fn at(index: i32) -> i64 {
        if index < 2 { index as i64 } else { at(index - 1) + at(index - 2) }
    }
    if index < 0 { -1 } else { at(index) }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut index = -2;
    while index <= 34 {
        signed(fibonacci(index));
        space();
        index += 1;
    }
    line();
    0
}
