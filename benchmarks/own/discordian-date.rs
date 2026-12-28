//! Dates in the Discordian calendar: five seasons of 73 days, weeks of five days that begin anew with every year, and
//! a leap day that belongs to none of them.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say};

fn is_leap(year: u32) -> bool {
    year % 4 == 0 && year % 100 != 0 || year % 400 == 0
}

/// Days that are gone in a year without a leap day.
fn before_month(month: u32) -> u32 {
    let mut days = 0;
    let mut earlier = 1;
    while earlier < month {
        days += if earlier == 2 {
            28
        } else if earlier == 4 || earlier == 6 || earlier == 9 || earlier == 11 {
            30
        } else {
            31
        };
        earlier += 1;
    }
    days
}

fn weekday(index: u32) {
    if index == 0 {
        say!('S' 'w' 'e' 'e' 't' 'm' 'o' 'r' 'n');
    } else if index == 1 {
        say!('B' 'o' 'o' 'm' 't' 'i' 'm' 'e');
    } else if index == 2 {
        say!('P' 'u' 'n' 'g' 'e' 'n' 'd' 'a' 'y');
    } else if index == 3 {
        say!('P' 'r' 'i' 'c' 'k' 'l' 'e' '-' 'P' 'r' 'i' 'c' 'k' 'l' 'e');
    } else {
        say!('S' 'e' 't' 't' 'i' 'n' 'g' ' ' 'O' 'r' 'a' 'n' 'g' 'e');
    }
}

fn season(index: u32) {
    if index == 0 {
        say!('C' 'h' 'a' 'o' 's');
    } else if index == 1 {
        say!('D' 'i' 's' 'c' 'o' 'r' 'd');
    } else if index == 2 {
        say!('C' 'o' 'n' 'f' 'u' 's' 'i' 'o' 'n');
    } else if index == 3 {
        say!('B' 'u' 'r' 'e' 'a' 'u' 'c' 'r' 'a' 'c' 'y');
    } else {
        say!('T' 'h' 'e' ' ' 'A' 'f' 't' 'e' 'r' 'm' 'a' 't' 'h');
    }
}

fn show(year: u32, month: u32, day: u32) {
    number(year as u64);
    put(b'-');
    number(month as u64);
    put(b'-');
    number(day as u64);
    say!(':' ' ');
    if is_leap(year) && month == 2 && day == 29 {
        say!('S' 't' '.' ' ' 'T' 'i' 'b' '\'' 's' ' ' 'D' 'a' 'y');
    } else {
        let gone = before_month(month) + day - 1;
        weekday(gone % 5);
        say!(',' ' ');
        season(gone / 73);
        say!(' ');
        number(gone as u64 % 73 + 1);
    }
    say!(',' ' ' 'Y' 'O' 'L' 'D' ' ');
    number(year as u64 + 1166);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(2010, 7, 22);
    show(2012, 2, 28);
    show(2012, 2, 29);
    show(2012, 3, 1);
    show(2012, 9, 2);
    show(2012, 12, 31);
    show(2011, 9, 5);
    show(2000, 3, 13);
    0
}
