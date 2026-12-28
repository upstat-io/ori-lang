//! Finds a birthday among ten dates from what two people say about it, of whom one was told the month and the other the
//! day. Each thing they say leaves fewer dates.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

/// The dates, as the month times 100 plus the day.
fn date(index: u32) -> u32 {
    if index < 3 {
        if index < 2 { 515 + index } else { 519 }
    } else if index < 5 {
        614 + index
    } else if index < 7 {
        704 + index * 2
    } else if index < 9 {
        807 + index
    } else {
        817
    }
}

/// How many of the dates that are left have the same day, or the same month.
fn alike(left: u32, index: u32, by_day: bool) -> u32 {
    let mut found = 0;
    let mut other = 0;
    while other < 10 {
        if left >> other & 1 == 1 {
            let same =
                if by_day { date(index) % 100 == date(other) % 100 } else { date(index) / 100 == date(other) / 100 };
            found += same as u32;
        }
        other += 1;
    }
    found
}

/// Whether the one who knows the month can be sure that the other does not know the date.
fn nobody_knows_by_day(left: u32, index: u32) -> bool {
    let mut other = 0;
    while other < 10 {
        if date(other) / 100 == date(index) / 100 && alike(left, other, true) == 1 {
            return false;
        }
        other += 1;
    }
    true
}

/// The dates that are left after one of the three sentences.
fn after(sentence: u32, left: u32) -> u32 {
    let mut kept = 0;
    let mut index = 0;
    while index < 10 {
        let fits = if sentence == 0 {
            alike(left, index, false) > 1 && nobody_knows_by_day(left, index)
        } else {
            alike(left, index, sentence == 1) == 1
        };
        if left >> index & 1 == 1 && fits {
            kept |= 1 << index;
        }
        index += 1;
    }
    kept
}

fn show(left: u32) {
    let mut index = 0;
    while index < 10 {
        if left >> index & 1 == 1 {
            let month = date(index) / 100;
            if month == 5 {
                say!('M' 'a' 'y');
            } else if month == 6 {
                say!('J' 'u' 'n' 'e');
            } else if month == 7 {
                say!('J' 'u' 'l' 'y');
            } else {
                say!('A' 'u' 'g' 'u' 's' 't');
            }
            say!(' ');
            number(date(index) as u64 % 100);
            say!(' ');
        }
        index += 1;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut left = 0b11_1111_1111;
    show(left);
    let mut sentence = 0;
    while sentence < 3 {
        left = after(sentence, left);
        show(left);
        sentence += 1;
    }
    0
}
