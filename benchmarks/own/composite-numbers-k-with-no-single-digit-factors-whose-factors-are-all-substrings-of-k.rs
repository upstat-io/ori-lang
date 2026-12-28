//! The first ten numbers that are no primes, have no prime factor below ten, and hold each of their prime factors among
//! their own digits.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number};

fn holds(mut value: u32, part: u32) -> bool {
    let mut size = 10;
    while size <= part {
        size *= 10;
    }
    while value >= part {
        if value % size == part {
            return true;
        }
        value /= 10;
    }
    false
}

fn holds_its_factors(value: u32) -> bool {
    if value % 3 == 0 || value % 5 == 0 || value % 7 == 0 {
        return false;
    }
    let mut left = value;
    let mut factor = 11;
    while factor * factor <= left {
        if left % factor == 0 {
            if !holds(value, factor) {
                return false;
            }
            left /= factor;
        } else {
            factor += 2;
        }
    }
    left < value && holds(value, left)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut candidate = 11;
    while found < 10 {
        if holds_its_factors(candidate) {
            number(candidate as u64);
            line();
            found += 1;
        }
        candidate += 2;
    }
    0
}
