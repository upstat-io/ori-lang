//! What becomes of a number when it is replaced by the sum of its proper divisors again and again.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::divisor_sum;
use shared::{line, number, say, space};

/// A sequence that rises above this is given up.
fn is_too_large(term: u64) -> bool {
    term > 1 << 47
}

fn next(term: u64) -> u64 {
    divisor_sum(term) - term
}

/// Whether the sequence from `start` has this term among its first ones. It is walked through again, because there is
/// nowhere to keep it.
fn is_among(start: u64, terms: u32, wanted: u64) -> bool {
    let mut term = start;
    let mut index = 1;
    loop {
        if term == wanted {
            return true;
        }
        if index == terms {
            return false;
        }
        term = next(term);
        index += 1;
    }
}

fn classify(start: u64) {
    number(start);
    say!(':');
    let mut term = start;
    let mut terms = 1;
    loop {
        let after = next(term);
        space();
        number(after);
        if after == 0 {
            say!(' ' 't' 'e' 'r' 'm' 'i' 'n' 'a' 't' 'i' 'n' 'g');
        } else if after == start {
            if terms == 1 {
                say!(' ' 'p' 'e' 'r' 'f' 'e' 'c' 't');
            } else if terms == 2 {
                say!(' ' 'a' 'm' 'i' 'c' 'a' 'b' 'l' 'e');
            } else {
                say!(' ' 's' 'o' 'c' 'i' 'a' 'b' 'l' 'e');
            }
        } else if after == term {
            say!(' ' 'a' 's' 'p' 'i' 'r' 'i' 'n' 'g');
        } else if is_too_large(after) || terms == 15 {
            say!(' ' 'n' 'o' 'n' '-' 't' 'e' 'r' 'm' 'i' 'n' 'a' 't' 'i' 'n' 'g');
        } else if is_among(start, terms, after) {
            say!(' ' 'c' 'y' 'c' 'l' 'i' 'c');
        } else {
            term = after;
            terms += 1;
            continue;
        }
        line();
        return;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut start = 1;
    while start <= 12 {
        classify(start);
        start += 1;
    }
    classify(28);
    classify(496);
    classify(220);
    classify(1184);
    classify(12_496);
    classify(1_264_460);
    classify(790);
    classify(909);
    classify(562);
    classify(1064);
    classify(1488);
    classify(15_355_717_786_080);
    0
}
