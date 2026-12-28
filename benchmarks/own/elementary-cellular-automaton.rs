//! Rows of 64 cells, of which each depends on three cells of the row before. A row is one number, and its first cell is
//! the neighbour of its last. Shows how rules 30, 90 and 110 begin, and where rule 110 is after 20 million rows.
#![no_std]
#![no_main]

mod shared;

use shared::{in_base, line, number, put, say};

fn step(row: u64, rule: u8) -> u64 {
    let left = row >> 1 | row << 63;
    let right = row << 1 | row >> 63;
    let mut next = 0;
    let mut pattern = 0;
    while pattern < 8 {
        if rule >> pattern & 1 == 1 {
            // Turning the bits around where the pattern has a zero leaves ones exactly where all three cells fit.
            let from_left = if pattern & 4 == 0 { !left } else { left };
            let from_middle = if pattern & 2 == 0 { !row } else { row };
            let from_right = if pattern & 1 == 0 { !right } else { right };
            next |= from_left & from_middle & from_right;
        }
        pattern += 1;
    }
    next
}

fn show(row: u64) {
    let mut cell = 64;
    while cell > 0 {
        cell -= 1;
        put(if row >> cell & 1 == 1 { b'#' } else { b'.' });
    }
    line();
}

fn evolve(rule: u8) {
    say!('r' 'u' 'l' 'e' ' ');
    number(rule as u64);
    line();
    let mut row = 1 << 32;
    let mut shown = 0;
    while shown < 32 {
        show(row);
        row = step(row, rule);
        shown += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    evolve(30);
    evolve(90);
    evolve(110);
    let mut row = 1;
    let mut generation = 0;
    while generation < 20_000_000 {
        row = step(row, 110);
        generation += 1;
    }
    show(row);
    in_base(row, 16);
    line();
    0
}
