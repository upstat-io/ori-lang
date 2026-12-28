//! Numbers whose English name has no letter e: those up to 1,000 and from there to 4,000, and how many there are up to
//! several powers of ten.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say, space};

/// Two, four and six are the only digits without an e, and thirty, forty, fifty and sixty the only tens. The words
/// hundred and all from one to twelve but these have one, as have the words for the numbers in between.
fn group_is_eban(group: u64) -> bool {
    let tens = group / 10;
    let ones = group % 10;
    (tens == 0 || tens >= 3 && tens <= 6) && (ones == 0 || ones == 2 || ones == 4 || ones == 6)
}

/// Thousand, million and billion have none, so each group of three digits is looked at by itself.
fn is_eban(mut value: u64) -> bool {
    if value == 0 {
        return false;
    }
    while value > 0 {
        if !group_is_eban(value % 1000) {
            return false;
        }
        value /= 1000;
    }
    true
}

fn list(from: u64, to: u64) {
    let mut found = 0;
    let mut value = from;
    while value <= to {
        if is_eban(value) {
            number(value);
            space();
            found += 1;
        }
        value += 1;
    }
    line();
    number(found);
    line();
}

fn count(to: u64) {
    let mut found = 0;
    let mut value = 1;
    while value <= to {
        found += is_eban(value) as u64;
        value += 1;
    }
    number(found);
    say!(' ' 'u' 'p' ' ' 't' 'o' ' ');
    number(to);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    list(1, 1000);
    list(1000, 4000);
    count(10_000);
    count(100_000);
    count(1_000_000);
    count(10_000_000);
    0
}
