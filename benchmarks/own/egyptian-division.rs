//! Divides by doubling: a table holds the powers of two and as many times the divisor, and its rows are then taken from
//! the last to the first. Here the table is what the calls of a function have in their variables.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

/// One row of the table. Gives the quotient that this row and all larger ones make up.
fn row(dividend: u64, power: u64, doubling: u64, divisor: u64) -> u64 {
    // The larger rows come first. Each knows from the answer how much is used up.
    let answer = if doubling <= dividend - doubling { row(dividend, power * 2, doubling * 2, divisor) } else { 0 };
    let used = answer * divisor;
    if used + doubling <= dividend { answer + power } else { answer }
}

fn quotient(dividend: u64, divisor: u64) -> u64 {
    if divisor > dividend { 0 } else { row(dividend, 1, divisor, divisor) }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let answer = quotient(580, 34);
    say!('5' '8' '0' ' ' '/' ' ' '3' '4' ' ' '=' ' ');
    number(answer);
    say!(' ' 'r' 'e' 's' 't' ' ');
    number(580 - answer * 34);
    line();
    let mut right = 0;
    let mut dividend = 1;
    while dividend <= 1000 {
        let mut divisor = 1;
        while divisor <= 1000 {
            right += (quotient(dividend * 1_000_003, divisor) == dividend * 1_000_003 / divisor) as u64;
            divisor += 1;
        }
        dividend += 1;
    }
    number(right);
    line();
    0
}
