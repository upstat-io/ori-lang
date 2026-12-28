//! The first 15 rows of Bernoulli's triangle. Every row begins with 1 and ends with a power of two, and everything
//! between is the sum of the two entries above it.
#![no_std]
#![no_main]

mod shared;

use shared::{line, right};

fn entry(row: u32, column: u32) -> u32 {
    if column == 0 {
        1
    } else if column == row {
        1 << row
    } else {
        entry(row - 1, column - 1) + entry(row - 1, column)
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut row = 0;
    while row < 15 {
        let mut column = 0;
        while column <= row {
            right(entry(row, column) as u64, 6);
            column += 1;
        }
        line();
        row += 1;
    }
    0
}
