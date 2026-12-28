//! The years from 2008 to 2121 in which the 25th of December is a Sunday.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

/// Zeller's congruence, with 0 for Saturday. January and February count as months of the year before.
fn weekday(day: u32, month: u32, year: u32) -> u32 {
    let month = if month < 3 { month + 12 } else { month };
    let year = if month > 12 { year - 1 } else { year };
    (day + 13 * (month + 1) / 5 + year + year / 4 - year / 100 + year / 400) % 7
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut year = 2008;
    while year <= 2121 {
        if weekday(25, 12, year) == 1 {
            number(year as u64);
            space();
        }
        year += 1;
    }
    line();
    0
}
