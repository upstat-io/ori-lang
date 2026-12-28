//! All ways to choose three of the numbers from 0 to 4, in order, and how many ways there are to choose 12 of 26,
//! counted one by one.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

/// Each bit of `chosen` stands for a number. Gives how many choices there are.
fn choose(size: u32, limit: u32, next: u32, chosen: u32, shown: bool) -> u32 {
    if size == 0 {
        if shown {
            show(chosen, limit);
        }
        return 1;
    }
    let mut found = 0;
    let mut candidate = next;
    while candidate + size <= limit {
        found += choose(size - 1, limit, candidate + 1, chosen | 1 << candidate, shown);
        candidate += 1;
    }
    found
}

fn show(chosen: u32, limit: u32) {
    let mut candidate = 0;
    while candidate < limit {
        if chosen & 1 << candidate != 0 {
            number(candidate as u64);
            space();
        }
        candidate += 1;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    number(choose(3, 5, 0, 0, true) as u64);
    line();
    number(choose(12, 26, 0, 0, false) as u64);
    line();
    0
}
