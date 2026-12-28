//! The day of the week of seven dates by Conway's rule: every year has days that all fall on the same day of the week,
//! and one of them is near.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say};

fn is_leap(year: u32) -> bool {
    year % 4 == 0 && year % 100 != 0 || year % 400 == 0
}

/// 0 for Sunday.
fn doomsday(year: u32) -> u32 {
    (2 + 5 * (year % 4) + 4 * (year % 100) + 6 * (year % 400)) % 7
}

/// The first day of a month that falls on the day of the week that the year's rule names, a digit for each month.
fn first_doomsday(month: u32, leap: bool) -> u32 {
    let days: u64 = if leap { 0x5735_1462_4714 } else { 0x5735_1462_4773 };
    (days >> (month * 4 - 4) & 15) as u32
}

fn show(year: u32, month: u32, day: u32) {
    number(year as u64);
    put(b'-');
    put(b'0' + (month / 10) as u8);
    put(b'0' + (month % 10) as u8);
    put(b'-');
    put(b'0' + (day / 10) as u8);
    put(b'0' + (day % 10) as u8);
    put(b' ');
    let weekday = (doomsday(year) + day + 35 - first_doomsday(month, is_leap(year))) % 7;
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
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(1800, 1, 6);
    show(1875, 3, 29);
    show(1915, 12, 7);
    show(1970, 12, 23);
    show(2043, 5, 14);
    show(2077, 2, 12);
    show(2101, 4, 2);
    0
}
