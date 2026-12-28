//! Numbers in which all groups of neighbouring digits have different products: those below 100, the largest, and how
//! many there are with one to eight digits. The digits of a number are kept with four bits to each.
#![no_std]
#![no_main]

mod shared;

use shared::{in_base, line, number, right, say};

/// Whether some group of digits after this one has the same product. Groups come in the order of their first digit, and
/// then in the order of their length.
fn is_repeated(digits: u32, count: u32, start: u32, length: u32, product: u32) -> bool {
    let mut first = start;
    while first < count {
        let mut other = 1;
        let mut place = first;
        while place < count {
            other *= digits >> (place * 4) & 15;
            place += 1;
            if other == product && (first > start || place > start + length) {
                return true;
            }
        }
        first += 1;
    }
    false
}

fn is_colorful(digits: u32, count: u32) -> bool {
    let mut start = 0;
    while start < count {
        let mut product = 1;
        let mut length = 0;
        while start + length < count {
            product *= digits >> ((start + length) * 4) & 15;
            length += 1;
            if is_repeated(digits, count, start, length, product) {
                return false;
            }
        }
        start += 1;
    }
    true
}

/// Counts the colorful numbers of this length that begin with these digits. In numbers with more than one digit there
/// is neither a zero nor a one, and no digit comes twice.
fn count_from(digits: u32, count: u32, wanted: u32, used: u32) -> u32 {
    if count == wanted {
        return is_colorful(digits, count) as u32;
    }
    let mut found = 0;
    let mut digit = 2;
    while digit <= 9 {
        if used >> digit & 1 == 0 {
            found += count_from(digits << 4 | digit, count + 1, wanted, used | 1 << digit);
        }
        digit += 1;
    }
    found
}

/// The largest colorful number that begins with these digits, or zero.
fn largest_from(digits: u32, count: u32, used: u32) -> u32 {
    if count == 8 {
        return if is_colorful(digits, count) { digits } else { 0 };
    }
    let mut digit = 9;
    while digit >= 2 {
        if used >> digit & 1 == 0 {
            let found = largest_from(digits << 4 | digit, count + 1, used | 1 << digit);
            if found > 0 {
                return found;
            }
        }
        digit -= 1;
    }
    0
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut value = 0;
    let mut found = 0;
    while value < 100 {
        let count = if value < 10 { 1 } else { 2 };
        if is_colorful(value / 10 << 4 | value % 10, count) {
            right(value as u64, 3);
            found += 1;
            if found % 11 == 0 {
                line();
            }
        }
        value += 1;
    }
    in_base(largest_from(0, 0, 0) as u64, 16);
    line();
    let mut total = 0;
    let mut wanted = 1;
    while wanted <= 8 {
        // Zero and one are colorful as well, when they stand alone.
        let alone = if wanted == 1 { 2 } else { 0 };
        let count = alone + count_from(0, 0, wanted, 0);
        number(wanted as u64);
        say!(':' ' ');
        number(count as u64);
        line();
        total += count;
        wanted += 1;
    }
    number(total as u64);
    line();
    0
}
