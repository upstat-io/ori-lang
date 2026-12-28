//! Piles of sand on 3 by 3 cells. Two piles are added cell by cell, and then every cell with four grains or more gives
//! one to each of its neighbours until none is left. One pile changes nothing when it is added.
//!
//! A pile is one number with five bits to a cell.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say, space};

/// A pile from its nine cells, row by row.
macro_rules! pile {
    ($($cell:literal)+) => {{
        let mut pile: u64 = 0;
        $(pile = pile << 5 | $cell;)+
        pile
    }};
}

fn grains(pile: u64, row: i32, column: i32) -> u64 {
    pile >> (40 - 5 * (row * 3 + column)) & 31
}

/// Grains that fall beside the board are gone.
fn one_at(row: i32, column: i32) -> u64 {
    if row < 0 || row > 2 || column < 0 || column > 2 { 0 } else { 1 << (40 - 5 * (row * 3 + column)) }
}

fn toppled_once(pile: u64) -> u64 {
    let mut row = 0;
    while row < 3 {
        let mut column = 0;
        while column < 3 {
            if grains(pile, row, column) >= 4 {
                return pile - 4 * one_at(row, column)
                    + one_at(row - 1, column)
                    + one_at(row + 1, column)
                    + one_at(row, column - 1)
                    + one_at(row, column + 1);
            }
            column += 1;
        }
        row += 1;
    }
    pile
}

fn stable(mut pile: u64) -> u64 {
    loop {
        let after = toppled_once(pile);
        if after == pile {
            break pile;
        }
        pile = after;
    }
}

fn show(pile: u64) {
    let mut row = 0;
    while row < 3 {
        let mut column = 0;
        while column < 3 {
            number(grains(pile, row, column));
            space();
            column += 1;
        }
        line();
        row += 1;
    }
    line();
}

fn report(name: u8, holds: bool) {
    put(name);
    say!(' ');
    if holds {
        say!('y' 'e' 's');
    } else {
        say!('n' 'o');
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut avalanche = pile!(4 3 3 3 1 2 0 2 3);
    show(avalanche);
    while toppled_once(avalanche) != avalanche {
        avalanche = toppled_once(avalanche);
        show(avalanche);
    }
    let first = pile!(1 2 0 2 1 1 0 1 3);
    let second = pile!(2 1 3 1 0 1 0 1 0);
    show(stable(first + second));
    report(b'a', stable(first + second) == stable(second + first));
    let threes = pile!(3 3 3 3 3 3 3 3 3);
    let identity = pile!(2 1 2 1 0 1 2 1 2);
    show(stable(threes + identity));
    report(b'b', stable(threes + identity) == threes);
    show(stable(identity + identity));
    report(b'c', stable(identity + identity) == identity);
    // Every pile that can be made by adding sand to the fullest one is left unchanged by the identity.
    let mut unchanged = true;
    let mut added = 0;
    while added < 5000 {
        let more = pile!(1 0 0 0 0 0 0 0 0) * (added % 4) + pile!(0 0 0 0 1 0 0 0 0) * (added / 4 % 4) + added % 7;
        let reachable = stable(threes + more);
        unchanged &= stable(reachable + identity) == reachable;
        added += 1;
    }
    report(b'd', unchanged);
    0
}
