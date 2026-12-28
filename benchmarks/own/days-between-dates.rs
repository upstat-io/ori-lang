//! How many days lie between two dates, and that counting the days one by one for a thousand years gives the same.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say, signed};

/// The number of a day in a calendar that begins with the first of March of the year 0, so that a leap day ends a year.
fn day_number(year: i64, month: i64, day: i64) -> i64 {
    let years = if month < 3 { year - 1 } else { year };
    let months = (month + 9) % 12;
    365 * years + years / 4 - years / 100 + years / 400 + (153 * months + 2) / 5 + day - 1
}

fn days_in(month: i64, year: i64) -> i64 {
    if month == 2 {
        if year % 4 == 0 && year % 100 != 0 || year % 400 == 0 { 29 } else { 28 }
    } else if month == 4 || month == 6 || month == 9 || month == 11 {
        30
    } else {
        31
    }
}

fn two_digits(value: i64) {
    put(b'0' + (value / 10) as u8);
    put(b'0' + (value % 10) as u8);
}

fn date(year: i64, month: i64, day: i64) {
    number(year as u64);
    put(b'-');
    two_digits(month);
    put(b'-');
    two_digits(day);
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    macro_rules! report {
        ($($year:literal $month:literal $day:literal to $later:literal $its_month:literal $its_day:literal;)+) => {
            $(
                date($year, $month, $day);
                say!(' ' 't' 'o' ' ');
                date($later, $its_month, $its_day);
                say!(':' ' ');
                signed(day_number($later, $its_month, $its_day) - day_number($year, $month, $day));
                line();
            )+
        };
    }
    report!(
        1970 1 1 to 2019 10 18;
        1995 11 21 to 1995 11 21;
        2019 1 1 to 2019 1 2;
        2019 1 2 to 2019 1 1;
        2019 1 1 to 2019 3 1;
        2020 1 1 to 2020 3 1;
        1902 1 1 to 1968 12 25;
        2090 1 1 to 2098 12 25;
    );
    let first = day_number(1600, 1, 1);
    let mut passed = 0;
    let mut wrong = 0;
    let mut year = 1600;
    while year < 2600 {
        let mut month = 1;
        while month <= 12 {
            let mut day = 1;
            while day <= days_in(month, year) {
                wrong += (day_number(year, month, day) - first != passed) as u64;
                passed += 1;
                day += 1;
            }
            month += 1;
        }
        year += 1;
    }
    signed(passed);
    say!(' ' 'd' 'a' 'y' 's' ',' ' ');
    number(wrong);
    say!(' ' 'w' 'r' 'o' 'n' 'g');
    line();
    0
}
