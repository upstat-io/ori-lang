//! Finds out where the 28 dominoes lie that were put together to a rectangle of 7 rows and 8 columns, for two of them,
//! and counts in how many ways such a rectangle can be laid when the values do not matter.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, space};

/// A row of a rectangle, with four bits for each value.
fn row(rectangle: u32, row: u32) -> u32 {
    macro_rules! rows {
        ($first:literal $second:literal $third:literal $fourth:literal $fifth:literal $sixth:literal $seventh:literal) => {
            if row == 0 {
                $first
            } else if row == 1 {
                $second
            } else if row == 2 {
                $third
            } else if row == 3 {
                $fourth
            } else if row == 4 {
                $fifth
            } else if row == 5 {
                $sixth
            } else {
                $seventh
            }
        };
    }
    if rectangle == 0 {
        rows!(0x0513_2231 0x0550_5246 0x4303_6620 0x0623_5126 0x1130_0245 0x2143_3466 0x6451_5414)
    } else {
        rows!(0x4622_0436 0x0425_1116 0x6605_6436 0x2560_5233 0x0113_0230 0x5314_4150 0x2554_2143)
    }
}

fn value(rectangle: u32, cell: u32) -> u32 {
    row(rectangle, cell / 8) >> (28 - cell % 8 * 4) & 15
}

/// The bit that stands for a domino. Turning it around makes no other domino of it.
fn domino(rectangle: u32, cell: u32, next: u32) -> u64 {
    let a = value(rectangle, cell);
    let b = value(rectangle, next);
    1 << if a < b { a * 7 + b } else { b * 7 + a }
}

/// There is one, at this cell or after it.
fn first_free(covered: u64, mut cell: u32) -> u32 {
    while covered >> cell & 1 == 1 {
        cell += 1;
    }
    cell
}

/// Counts the ways to cover what is left. The first free cell is the left or the upper half of a domino.
fn count(covered: u64, from: u32) -> u32 {
    if covered == 0xff_ffff_ffff_ffff {
        return 1;
    }
    let cell = first_free(covered, from);
    let mut found = 0;
    if cell % 8 < 7 && covered >> (cell + 1) & 1 == 0 {
        found += count(covered | 3 << cell, cell + 2);
    }
    if cell < 48 {
        found += count(covered | 257 << cell, cell + 1);
    }
    found
}

/// Counts the ways in which every domino comes once. Shows the first of them, for which `lying` holds the left halves
/// of the dominoes that lie from left to right.
fn solve(rectangle: u32, covered: u64, used: u64, lying: u64, from: u32, found: u32) -> u32 {
    if covered == 0xff_ffff_ffff_ffff {
        if found == 0 {
            show(rectangle, lying);
        }
        return found + 1;
    }
    let mut found = found;
    let cell = first_free(covered, from);
    if cell % 8 < 7 && covered >> (cell + 1) & 1 == 0 {
        let domino = domino(rectangle, cell, cell + 1);
        if used & domino == 0 {
            found = solve(rectangle, covered | 3 << cell, used | domino, lying | 1 << cell, cell + 2, found);
        }
    }
    if cell < 48 {
        let domino = domino(rectangle, cell, cell + 8);
        if used & domino == 0 {
            found = solve(rectangle, covered | 257 << cell, used | domino, lying, cell + 1, found);
        }
    }
    found
}

fn show(rectangle: u32, lying: u64) {
    // The upper halves of the dominoes that stand upright in the row before.
    let mut upper = 0;
    let mut start = 0;
    while start < 56 {
        let mut column = 0;
        while column < 8 {
            let cell = start + column;
            put(b'0' + value(rectangle, cell) as u8);
            if column < 7 {
                put(if lying >> cell & 1 == 1 { b'-' } else { b' ' });
            }
            column += 1;
        }
        line();
        let halves = lying >> start & 255;
        upper = !(halves | halves << 1 | upper) & 255;
        column = 0;
        while column < 8 && upper != 0 {
            put(if upper >> column & 1 == 1 { b'|' } else { b' ' });
            space();
            column += 1;
        }
        line();
        start += 8;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    number(solve(0, 0, 0, 0, 0, 0) as u64);
    line();
    line();
    number(solve(1, 0, 0, 0, 0, 0) as u64);
    line();
    line();
    number(count(0, 0) as u64);
    line();
    0
}
