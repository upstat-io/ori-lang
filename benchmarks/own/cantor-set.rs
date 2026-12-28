//! Draws the Cantor set: a line loses the middle third of each of its parts, again and again. A cell is gone as soon as
//! its number, written in base 3, has a one among the digits that have been looked at.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put};

/// Whether a cell is left when all parts down to this size have lost their middle.
fn is_left(cell: u8, part: u8) -> bool {
    let mut third = 27;
    while third >= part {
        if cell / third % 3 == 1 {
            return false;
        }
        third /= 3;
    }
    true
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut part = 81;
    while part > 0 {
        let mut cell = 0;
        while cell < 81 {
            put(if is_left(cell, part) { b'#' } else { b' ' });
            cell += 1;
        }
        line();
        part /= 3;
    }
    0
}
