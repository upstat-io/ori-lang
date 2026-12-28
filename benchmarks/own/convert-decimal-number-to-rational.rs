//! Decimal numbers as fractions in lowest terms. A number is given by its digits and how many of them stand behind the
//! point, and also by how many of its last digits repeat for ever.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{greatest_common_divisor, power};
use shared::{line, number, put, say};

fn show_decimal(digits: u64, decimals: u64, repeating: u64) {
    number(digits / power(10, decimals));
    put(b'.');
    let mut place = decimals;
    while place > 0 {
        if place == repeating {
            put(b'(');
        }
        place -= 1;
        put(b'0' + (digits / power(10, place) % 10) as u8);
    }
    if repeating > 0 {
        put(b')');
    }
}

fn report(digits: u64, decimals: u64, repeating: u64) {
    show_decimal(digits, decimals, repeating);
    // Moving the point behind the first group that repeats and taking away the number with the point before that group
    // leaves nothing behind the point.
    let numerator = if repeating > 0 { digits - digits / power(10, repeating) } else { digits };
    let fixed = power(10, decimals - repeating);
    let denominator = if repeating > 0 { power(10, decimals) - fixed } else { fixed };
    let common = greatest_common_divisor(numerator, denominator);
    say!(' ' '=' ' ');
    number(numerator / common);
    say!(' ' '/' ' ');
    number(denominator / common);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(9_054_054, 7, 0);
    report(518_518, 6, 0);
    report(75, 2, 0);
    report(9_054, 4, 3);
    report(518, 3, 3);
    report(3_1415, 4, 0);
    report(3, 1, 1);
    report(142_857, 6, 6);
    0
}
