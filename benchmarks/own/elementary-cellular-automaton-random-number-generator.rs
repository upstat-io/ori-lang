//! Random numbers from rule 30: the cell that is the only one at the start gives one bit in every generation. There are
//! 192 cells in three words, and the last is beside the first. Shows ten bytes and counts the ones of three million bits.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

/// The next generation of 64 cells. A cell lives on or comes to life if exactly one of these is true: its left neighbour
/// lives, or it lives itself or its right neighbour does.
fn next(left: u64, cells: u64, right: u64) -> u64 {
    (cells >> 1 | left << 63) ^ (cells | cells << 1 | right >> 63)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut a = 0;
    let mut b = 1 << 32;
    let mut c = 0;
    let mut generation = 0;
    let mut byte = 0;
    let mut ones = 0;
    while generation < 3_000_000 {
        let bit = b >> 32 & 1;
        ones += bit;
        if generation < 80 {
            byte = byte << 1 | bit;
            if generation % 8 == 7 {
                number(byte);
                space();
                byte = 0;
            }
        }
        let next_a = next(c, a, b);
        let next_b = next(a, b, c);
        c = next(b, c, a);
        a = next_a;
        b = next_b;
        generation += 1;
    }
    line();
    number(ones);
    line();
    0
}
