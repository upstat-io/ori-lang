//! Checks numbers whose last digit guards the others. A table says how each digit changes what is kept so far, and in
//! the end nothing may be left.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::digits;
use shared::{line, number, say};

/// A row of the table as a number of ten digits. The first row begins with a zero.
fn row(kept: u64) -> u64 {
    if kept == 0 {
        317_598_642
    } else if kept == 1 {
        7_092_154_863
    } else if kept == 2 {
        4_206_871_359
    } else if kept == 3 {
        1_750_983_426
    } else if kept == 4 {
        6_123_045_978
    } else if kept == 5 {
        3_674_209_581
    } else if kept == 6 {
        5_869_720_134
    } else if kept == 7 {
        8_945_362_017
    } else if kept == 8 {
        9_438_617_205
    } else {
        2_581_436_790
    }
}

fn entry(kept: u64, digit: u64) -> u64 {
    let mut row = row(kept);
    let mut left = 9 - digit;
    while left > 0 {
        row /= 10;
        left -= 1;
    }
    row % 10
}

fn is_right(value: u64) -> bool {
    let mut kept = 0;
    let mut left = digits(value, 10);
    while left > 0 {
        left -= 1;
        let mut part = value;
        let mut places = left;
        while places > 0 {
            part /= 10;
            places -= 1;
        }
        kept = entry(kept, part % 10);
    }
    kept == 0
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    macro_rules! report {
        ($($value:literal)+) => {
            $(
                number($value);
                if is_right($value) {
                    say!(' ' 'r' 'i' 'g' 'h' 't');
                } else {
                    say!(' ' 'w' 'r' 'o' 'n' 'g');
                }
                line();
            )+
        };
    }
    report!(5724 5727 112_946 112_949);
    let mut value = 0;
    let mut right = 0;
    while value < 100_000 {
        right += is_right(value) as u64;
        value += 1;
    }
    number(right);
    line();
    0
}
