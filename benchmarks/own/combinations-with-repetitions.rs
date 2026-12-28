//! All ways to choose two doughnuts of three kinds, and how many ways there are to choose three of ten kinds and
//! eleven of thirteen.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn kind(index: u32) {
    if index == 0 {
        say!('i' 'c' 'e' 'd' ' ');
    } else if index == 1 {
        say!('j' 'a' 'm' ' ');
    } else {
        say!('p' 'l' 'a' 'i' 'n' ' ');
    }
}

/// The choice is a number in base 16 with a digit for each doughnut.
fn choose(count: u32, kinds: u32, first: u32, chosen: u64, shown: bool) -> u32 {
    if count == 0 {
        if shown {
            kind((chosen >> 4 & 15) as u32);
            kind((chosen & 15) as u32);
            line();
        }
        return 1;
    }
    let mut found = 0;
    let mut next = first;
    while next < kinds {
        found += choose(count - 1, kinds, next, chosen << 4 | next as u64, shown);
        next += 1;
    }
    found
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    number(choose(2, 3, 0, 0, true) as u64);
    line();
    number(choose(3, 10, 0, 0, false) as u64);
    line();
    number(choose(11, 13, 0, 0, false) as u64);
    line();
    0
}
