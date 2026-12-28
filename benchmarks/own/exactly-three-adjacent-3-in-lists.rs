//! Whether a list of digits holds exactly three times the 3, and these beside each other.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

/// The list is a number whose digits are its members.
fn has_three_adjacent(list: u64) -> bool {
    let mut left = list;
    let mut threes = 0;
    let mut runs = 0;
    let mut in_run = false;
    while left > 0 {
        let is_three = left % 10 == 3;
        threes += is_three as u32;
        runs += (is_three && !in_run) as u32;
        in_run = is_three;
        left /= 10;
    }
    threes == 3 && runs == 1
}

fn report(list: u64) {
    number(list);
    if has_three_adjacent(list) {
        say!(' ' 't' 'r' 'u' 'e');
    } else {
        say!(' ' 'f' 'a' 'l' 's' 'e');
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(933_321_785);
    report(529_337_841);
    report(143_673_832);
    report(123_456_789);
    report(468_723_331);
    0
}
