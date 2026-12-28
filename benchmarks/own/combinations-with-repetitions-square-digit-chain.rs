//! How many numbers with up to 7, 8, 11 and 14 digits end at 1 when they are replaced by the sum of the squares of
//! their digits again and again. All orders of the same digits do the same, so only one of them is followed.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn ends_at_one(mut value: u32) -> bool {
    while value > 4 {
        let mut sum = 0;
        while value > 0 {
            let digit = value % 10;
            sum += digit * digit;
            value /= 10;
        }
        value = sum;
    }
    value == 1
}

/// In how many ways `count` of `places` places can be chosen.
fn choices(places: u64, count: u64) -> u64 {
    let mut choices = 1;
    let mut taken = 0;
    while taken < count {
        choices = choices * (places - taken) / (taken + 1);
        taken += 1;
    }
    choices
}

/// Decides how often this digit occurs, and goes on with the smaller ones. The places left over at the end hold zeros.
fn count(digit: u32, places: u64, sum: u32, orders: u64) -> u64 {
    if digit == 0 {
        return if sum > 0 && ends_at_one(sum) { orders } else { 0 };
    }
    let mut found = 0;
    let mut times = 0;
    while times <= places {
        found += count(digit - 1, places - times, sum + times as u32 * digit * digit, orders * choices(places, times));
        times += 1;
    }
    found
}

fn report(digits: u64) {
    number(digits);
    say!(':' ' ');
    number(count(9, digits, 0, 1));
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(7);
    report(8);
    report(11);
    report(14);
    0
}
