//! The first fifteen Catalan numbers from Pascal's triangle with nothing but sums and differences: in every second row
//! the entry in the middle, less the one beside it.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

fn pascal(row: u32, column: u32) -> u32 {
    if column == 0 || column == row {
        1
    } else if column > row {
        0
    } else {
        pascal(row - 1, column - 1) + pascal(row - 1, column)
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut n = 0;
    while n < 15 {
        number((pascal(2 * n, n) - pascal(2 * n, n + 1)) as u64);
        space();
        n += 1;
    }
    line();
    0
}
