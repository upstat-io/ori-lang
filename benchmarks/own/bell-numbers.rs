//! In how many ways a set can be divided, for sets of up to 24 things, and the first ten rows of the Bell triangle.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say, space};

/// The ways to divide so many things into so many groups. The last thing is a group of its own or joins one of them.
fn ways(things: u32, groups: u32) -> u64 {
    if groups == 0 || groups > things {
        (things == 0 && groups == 0) as u64
    } else {
        ways(things - 1, groups - 1) + groups as u64 * ways(things - 1, groups)
    }
}

fn bell(things: u32) -> u64 {
    let mut sum = 0;
    let mut groups = 0;
    while groups <= things {
        sum += ways(things, groups);
        groups += 1;
    }
    sum
}

/// An entry of the triangle. A row starts with the last entry of the row before, and every other entry is the sum of the
/// one to its left and the one above that.
fn triangle(row: u32, column: u32) -> u64 {
    if row == 0 {
        1
    } else if column == 0 {
        triangle(row - 1, row - 1)
    } else {
        triangle(row, column - 1) + triangle(row - 1, column - 1)
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut things = 0;
    while things <= 24 {
        number(things as u64);
        say!(':' ' ');
        number(bell(things));
        line();
        things += 1;
    }
    let mut row = 0;
    while row < 10 {
        let mut column = 0;
        while column <= row {
            number(triangle(row, column));
            space();
            column += 1;
        }
        line();
        row += 1;
    }
    0
}
