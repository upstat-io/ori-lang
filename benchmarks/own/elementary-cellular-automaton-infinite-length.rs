//! Cellular automata whose line has no end: what is beyond the cells that are kept is the same as the outermost of
//! them, turned over. 25 generations of the rules 90 and 30.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put, say};

/// The next generation. One cell more on each side comes into view, and `outside` is what lies beyond, on both sides.
fn next(rule: u64, cells: u64, width: u32, outside: u64) -> u64 {
    let mut after = 0;
    let mut place = 0;
    while place < width + 2 {
        macro_rules! at {
            ($shift:expr) => {{
                // Counted from the right end of the old line, whose first cell is two places up.
                let at = place + $shift;
                if at >= 2 && at < width + 2 { cells >> (at - 2) & 1 } else { outside }
            }};
        }
        let around = at!(2) << 2 | at!(1) << 1 | at!(0);
        after |= (rule >> around & 1) << place;
        place += 1;
    }
    after
}

fn show(rule: u64) {
    say!('R' 'u' 'l' 'e' ' ');
    shared::number(rule);
    line();
    let mut cells = 1;
    let mut width = 1;
    let mut outside = 0;
    let mut generation = 0;
    while generation < 25 {
        let mut indent = generation;
        while indent < 25 {
            put(if outside == 1 { b'#' } else { b'.' });
            indent += 1;
        }
        let mut place = width;
        while place > 0 {
            place -= 1;
            put(if cells >> place & 1 == 1 { b'#' } else { b'.' });
        }
        while indent > generation {
            put(if outside == 1 { b'#' } else { b'.' });
            indent -= 1;
        }
        line();
        cells = next(rule, cells, width, outside);
        outside = if outside == 1 { rule >> 7 & 1 } else { rule & 1 };
        width += 2;
        generation += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(90);
    show(30);
    0
}
