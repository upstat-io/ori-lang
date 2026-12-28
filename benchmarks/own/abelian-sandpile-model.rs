//! Sand falls grain by grain on the middle of a board of 15 by 15 cells. A cell with four grains or more gives one to
//! each of its four neighbours, and what leaves the board is lost.
//!
//! A row is one number with four bits to a cell, so that all cells of a row topple at once.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put, space};

/// The cells that have at least four grains, each marked by a one. No cell ever holds more than seven.
fn toppling(row: u64) -> u64 {
    row >> 2 & 0x1111_1111_1111_1111
}

/// What a row holds after its own cells have toppled and those of its neighbours. The lowest four bits lie outside of
/// the board, on the right. On the left the grains fall off by themselves.
fn settled(row: u64, above: u64, here: u64, below: u64) -> u64 {
    row - here * 4 + above + below + ((here << 4) + (here >> 4) & !0xf)
}

fn show(row: u64) {
    let mut cell = 16;
    while cell > 1 {
        cell -= 1;
        put(b'0' + (row >> (cell * 4) & 0xf) as u8);
        space();
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut a = 0;
    let mut b = 0;
    let mut c = 0;
    let mut d = 0;
    let mut e = 0;
    let mut f = 0;
    let mut g = 0;
    let mut h = 0;
    let mut i = 0;
    let mut j = 0;
    let mut k = 0;
    let mut l = 0;
    let mut m = 0;
    let mut n = 0;
    let mut o = 0;
    let mut grains = 0;
    while grains < 400_000 {
        grains += 1;
        h += 1 << 32;
        loop {
            // What topples in the row above is worked out from its old state, so it is kept until this row is done.
            let mut above = 0;
            let mut any = 0;
            macro_rules! topple {
                ($($row:ident $below:expr;)+) => {
                    $({
                        let here = toppling($row);
                        $row = settled($row, above, here, toppling($below));
                        above = here;
                        any |= here;
                    })+
                };
            }
            topple!(a b; b c; c d; d e; e f; f g; g h; h i; i j; j k; k l; l m; m n; n o;);
            let here = toppling(o);
            o = settled(o, above, here, 0);
            any |= here;
            if any == 0 {
                break;
            }
        }
    }
    macro_rules! show_rows {
        ($($row:ident)+) => { $(show($row);)+ };
    }
    show_rows!(a b c d e f g h i j k l m n o);
    0
}
