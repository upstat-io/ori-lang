//! On which day of the week Christmas 2021 and New Year 2022 fell, and how often each day has them in 400 years, after
//! which everything repeats.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say, space};

/// 0 for Sunday, by Sakamoto's method. How far each month moves the days on is one digit of a number, with January at
/// its lower end, and January and February count as months of the year before.
fn weekday(day: u32, month: u32, year: u32) -> u32 {
    let shift = (0x4264_1530_5230_u64 >> (month * 4 - 4) & 15) as u32;
    let year = if month < 3 { year - 1 } else { year };
    (year + year / 4 - year / 100 + year / 400 + shift + day) % 7
}

fn say_day(weekday: u32) {
    if weekday == 0 {
        say!('S' 'u' 'n');
    } else if weekday == 1 {
        say!('M' 'o' 'n');
    } else if weekday == 2 {
        say!('T' 'u' 'e' 's');
    } else if weekday == 3 {
        say!('W' 'e' 'd' 'n' 'e' 's');
    } else if weekday == 4 {
        say!('T' 'h' 'u' 'r' 's');
    } else if weekday == 5 {
        say!('F' 'r' 'i');
    } else {
        say!('S' 'a' 't' 'u' 'r');
    }
    say!('d' 'a' 'y');
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    say_day(weekday(25, 12, 2021));
    line();
    say_day(weekday(1, 1, 2022));
    line();
    let mut day = 0;
    while day < 7 {
        let mut christmas = 0;
        let mut new_year = 0;
        let mut year = 1601;
        while year <= 2000 {
            christmas += (weekday(25, 12, year) == day) as u64;
            new_year += (weekday(1, 1, year) == day) as u64;
            year += 1;
        }
        say_day(day);
        space();
        number(christmas);
        space();
        number(new_year);
        line();
        day += 1;
    }
    0
}
