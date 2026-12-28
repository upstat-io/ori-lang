//! The calendar of the year 1969, three months beside each other, in 68 columns.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, right, say, space};

fn days_in(month: u64, year: u64) -> u64 {
    if month == 2 {
        if year % 4 == 0 && year % 100 != 0 || year % 400 == 0 { 29 } else { 28 }
    } else if month == 4 || month == 6 || month == 9 || month == 11 {
        30
    } else {
        31
    }
}

/// The day of the week on which a month begins, with 0 for Monday.
fn first_weekday(month: u64, year: u64) -> u64 {
    // The first of January of the year 1 was a Monday in this calendar.
    let years = year - 1;
    let mut days = years * 365 + years / 4 - years / 100 + years / 400;
    let mut earlier = 1;
    while earlier < month {
        days += days_in(earlier, year);
        earlier += 1;
    }
    days % 7
}

fn spaces(mut count: u32) {
    while count > 0 {
        space();
        count -= 1;
    }
}

/// The name in the middle of twenty columns.
fn name(month: u64) {
    macro_rules! centered {
        ($before:literal $after:literal $($letter:literal)+) => {{
            spaces($before);
            say!($($letter)+);
            spaces($after);
        }};
    }
    if month == 1 {
        centered!(6 7 'J' 'a' 'n' 'u' 'a' 'r' 'y')
    } else if month == 2 {
        centered!(6 6 'F' 'e' 'b' 'r' 'u' 'a' 'r' 'y')
    } else if month == 3 {
        centered!(7 8 'M' 'a' 'r' 'c' 'h')
    } else if month == 4 {
        centered!(7 8 'A' 'p' 'r' 'i' 'l')
    } else if month == 5 {
        centered!(8 9 'M' 'a' 'y')
    } else if month == 6 {
        centered!(8 8 'J' 'u' 'n' 'e')
    } else if month == 7 {
        centered!(8 8 'J' 'u' 'l' 'y')
    } else if month == 8 {
        centered!(7 7 'A' 'u' 'g' 'u' 's' 't')
    } else if month == 9 {
        centered!(5 6 'S' 'e' 'p' 't' 'e' 'm' 'b' 'e' 'r')
    } else if month == 10 {
        centered!(6 7 'O' 'c' 't' 'o' 'b' 'e' 'r')
    } else if month == 11 {
        centered!(6 6 'N' 'o' 'v' 'e' 'm' 'b' 'e' 'r')
    } else {
        centered!(6 6 'D' 'e' 'c' 'e' 'm' 'b' 'e' 'r')
    }
}

/// One of the six weeks in which a month can have days.
fn week(month: u64, year: u64, week: u64) {
    let first = first_weekday(month, year);
    let mut weekday = 0;
    while weekday < 7 {
        let place = week * 7 + weekday;
        if place >= first && place < first + days_in(month, year) {
            right(place - first + 1, 2);
        } else {
            spaces(2);
        }
        if weekday < 6 {
            space();
        }
        weekday += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let year = 1969;
    spaces(32);
    number(year);
    line();
    let mut first = 1;
    while first <= 12 {
        // The names of the months, those of the days, and six weeks.
        let mut row = 0;
        while row < 8 {
            let mut month = first;
            while month < first + 3 {
                if row == 0 {
                    name(month);
                } else if row == 1 {
                    say!('M' 'o' ' ' 'T' 'u' ' ' 'W' 'e' ' ' 'T' 'h' ' ' 'F' 'r' ' ' 'S' 'a' ' ' 'S' 'u');
                } else {
                    week(month, year, row - 2);
                }
                if month < first + 2 {
                    spaces(4);
                }
                month += 1;
            }
            line();
            row += 1;
        }
        first += 3;
    }
    0
}
