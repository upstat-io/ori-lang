//! Day, month and year of a day that is given by its number in the 400 years after which the calendar repeats. Then
//! checks for all of them that the date leads back to the number.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put};

fn is_leap(year: u32) -> bool {
    year % 4 == 0 && year % 100 != 0 || year % 400 == 0
}

/// How many days have gone by when this year begins.
fn before_year(year: u32) -> u32 {
    if year == 0 {
        return 0;
    }
    // The leap years before it. The first one is the year 0.
    let last = year - 1;
    year * 365 + last / 4 - last / 100 + last / 400 + 1
}

/// How many days of the year have gone by when this month begins.
fn before_month(month: u32, leap: bool) -> u32 {
    let mut days = 0;
    let mut earlier = 1;
    while earlier < month {
        days += if earlier == 2 {
            28 + leap as u32
        } else if earlier == 4 || earlier == 6 || earlier == 9 || earlier == 11 {
            30
        } else {
            31
        };
        earlier += 1;
    }
    days
}

fn year(day: u32) -> u32 {
    let mut year = day / 366;
    while before_year(year + 1) <= day {
        year += 1;
    }
    year
}

fn month(day_of_year: u32, leap: bool) -> u32 {
    let mut month = 1;
    while month < 12 && before_month(month + 1, leap) <= day_of_year {
        month += 1;
    }
    month
}

/// A date as one number: the day, then two digits for the month and three for the year.
fn date(day: u32) -> u32 {
    let year = year(day);
    let leap = is_leap(year);
    let day_of_year = day - before_year(year);
    let month = month(day_of_year, leap);
    (day_of_year - before_month(month, leap) + 1) * 100_000 + month * 1000 + year
}

fn day_of(date: u32) -> u32 {
    let year = date % 1000;
    let month = date / 1000 % 100;
    before_year(year) + before_month(month, is_leap(year)) + date / 100_000 - 1
}

fn show(day: u32) {
    let date = date(day);
    number(date as u64 / 100_000);
    put(b'/');
    number(date as u64 / 1000 % 100);
    put(b'/');
    number(date as u64 % 1000);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(0);
    show(59);
    show(60);
    show(109_573);
    show(146_096);
    let mut right = 0;
    let mut day = 0;
    while day < 146_097 {
        right += (day_of(date(day)) == day) as u64;
        day += 1;
    }
    number(right);
    line();
    0
}
