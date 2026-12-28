//! Numbers that are the sum of their smallest divisors but not of all below them: the first eight, and how many
//! divisors it takes.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, right, say};

/// How far the sum of all divisors is above twice the number, or zero if it is not above it.
fn excess(value: u64) -> u64 {
    let mut sum = 1;
    let mut left = value;
    let mut factor = 2;
    while factor * factor <= left {
        // Up to three million there are at most four prime factors from 31 on, and they add less than a seventh.
        if factor == 31 && sum * left * 8 <= 2 * value * 7 {
            return 0;
        }
        let mut powers = 1;
        while left % factor == 0 {
            left /= factor;
            powers = powers * factor + 1;
        }
        sum *= powers;
        factor += if factor == 2 { 1 } else { 2 };
    }
    if left > 1 {
        sum *= left + 1;
    }
    if sum > 2 * value { sum - 2 * value } else { 0 }
}

fn count_divisors(value: u64) -> u64 {
    let mut found = 0;
    let mut divisor = 1;
    while divisor * divisor < value {
        if value % divisor == 0 {
            found += 2;
        }
        divisor += 1;
    }
    found + (divisor * divisor == value) as u64
}

/// How many of the smallest divisors add up to the number, or zero if none do. It is quicker to see whether some of the
/// largest make up what all divisors have too much.
fn divisors_needed(value: u64) -> u64 {
    let mut too_much = excess(value);
    if too_much == 0 {
        return 0;
    }
    let mut left_out = 1;
    let mut divisor = 2;
    while too_much > 0 {
        if value % divisor == 0 {
            let large = value / divisor;
            if large > too_much {
                return 0;
            }
            too_much -= large;
            left_out += 1;
        }
        divisor += 1;
    }
    count_divisors(value) - left_out
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut value = 2;
    while found < 8 {
        let needed = divisors_needed(value);
        if needed > 0 {
            right(value, 8);
            say!(' ' 'f' 'r' 'o' 'm' ' ');
            number(needed);
            line();
            found += 1;
        }
        value += 2;
    }
    0
}
