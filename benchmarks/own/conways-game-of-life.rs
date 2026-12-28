//! The game of life on a board of 16 rows with 64 cells each. A row is one number, and 64 cells are worked out at once.
//! Beyond the border nothing lives. Shows the blinker, which fits into 3 by 3 cells, then a glider that comes to rest in
//! a corner, and what five cells have grown into after 500,000 generations.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say};

/// The next state of a row. Each cell adds up its eight neighbours in binary, and all cells of the row do so side by
/// side: `ones` and `twos` hold the digits of all sums, and `more` marks the sums that are above three.
fn next(above: u64, row: u64, below: u64) -> u64 {
    let mut ones = 0;
    let mut twos = 0;
    let mut more = 0;
    let mut neighbour = 0;
    while neighbour < 8 {
        let cells = if neighbour < 3 {
            beside(above, neighbour)
        } else if neighbour < 6 {
            beside(below, neighbour - 3)
        } else {
            beside(row, (neighbour - 6) * 2)
        };
        let carry = ones & cells;
        ones ^= cells;
        more |= twos & carry;
        twos ^= carry;
        neighbour += 1;
    }
    twos & (ones | row) & !more
}

/// Each cell's neighbour to the left, the cell itself, or its neighbour to the right.
fn beside(row: u64, which: u32) -> u64 {
    if which == 0 {
        row >> 1
    } else if which == 1 {
        row
    } else {
        row << 1
    }
}

fn show(row: u64, width: u32) {
    let mut cell = width;
    while cell > 0 {
        cell -= 1;
        put(if row >> cell & 1 == 1 { b'#' } else { b'.' });
    }
    line();
}

fn blinker() {
    let mut top = 0b000;
    let mut middle = 0b111;
    let mut bottom = 0b000;
    let mut generation = 0;
    while generation < 3 {
        show(top, 3);
        show(middle, 3);
        show(bottom, 3);
        line();
        let next_top = next(0, top, middle) & 0b111;
        let next_middle = next(top, middle, bottom) & 0b111;
        bottom = next(middle, bottom, 0) & 0b111;
        top = next_top;
        middle = next_middle;
        generation += 1;
    }
}

/// Lets three rows of cells evolve in the middle of an empty board, until nothing changes or the limit is reached.
fn evolve(first: u64, second: u64, third: u64, limit: u32) {
    let mut a = 0;
    let mut b = 0;
    let mut c = 0;
    let mut d = 0;
    let mut e = 0;
    let mut f = 0;
    let mut g = 0;
    let mut h = first;
    let mut i = second;
    let mut j = third;
    let mut k = 0;
    let mut l = 0;
    let mut m = 0;
    let mut n = 0;
    let mut o = 0;
    let mut p = 0;
    let mut generation = 0;
    while generation < limit {
        // Each row is worked out from the old state of the row above it, which is kept until then.
        let mut changed = 0;
        let mut above = 0;
        macro_rules! advance {
            ($($row:ident $below:expr;)+) => {
                $({
                    let after = next(above, $row, $below);
                    changed |= after ^ $row;
                    above = $row;
                    $row = after;
                })+
            };
        }
        advance!(a b; b c; c d; d e; e f; f g; g h; h i; i j; j k; k l; l m; m n; n o; o p;);
        let after = next(above, p, 0);
        changed |= after ^ p;
        p = after;
        if changed == 0 {
            break;
        }
        generation += 1;
    }
    macro_rules! show_rows {
        ($($row:ident)+) => { $(show($row, 64);)+ };
    }
    show_rows!(a b c d e f g h i j k l m n o p);
    say!('a' 'f' 't' 'e' 'r' ' ');
    number(generation as u64);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    blinker();
    // A glider that heads for the lower right corner.
    evolve(0b010 << 8, 0b001 << 8, 0b111 << 8, 1000);
    // The R-pentomino.
    evolve(0b011 << 32, 0b110 << 32, 0b010 << 32, 500_000);
    0
}
