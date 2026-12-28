//! The first fifteen terms of the boustrophedon transform of six sequences, a column to each: one and then zeros, only
//! ones, ones of alternating sign, the primes, the Fibonacci numbers and the factorials.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::next_prime;
use shared::{line, signed, space};

fn binomial(n: i64, k: i64) -> i64 {
    let mut result = 1;
    let mut step = 0;
    while step < k {
        result = result * (n - step) / (step + 1);
        step += 1;
    }
    result
}

/// How many arrangements of so many things go up and down in turn. These numbers are the transform of one and then
/// zeros, and with them the transform of any other sequence is a sum.
fn zigzag(things: i64) -> i64 {
    if things < 2 {
        return 1;
    }
    let mut twice = 0;
    let mut left = 0;
    while left < things {
        twice += binomial(things - 1, left) * zigzag(left) * zigzag(things - 1 - left);
        left += 1;
    }
    twice / 2
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut row = 0;
    while row < 15 {
        let mut ones = 0;
        let mut alternating = 0;
        let mut primes = 0;
        let mut fibonacci = 0;
        let mut factorials = 0;
        // The terms that this column of the sequences has.
        let mut sign = 1;
        let mut prime = 2;
        let mut current = 1;
        let mut previous = 0;
        let mut factorial = 1;
        let mut column = 0;
        while column <= row {
            let weight = binomial(row, column) * zigzag(row - column);
            ones += weight;
            alternating += weight * sign;
            primes += weight * prime;
            fibonacci += weight * current;
            factorials += weight * factorial;
            sign = -sign;
            prime = next_prime(prime as u64) as i64;
            current += previous;
            previous = current - previous;
            column += 1;
            factorial *= column;
        }
        signed(zigzag(row));
        space();
        signed(ones);
        space();
        signed(alternating);
        space();
        signed(primes);
        space();
        signed(fibonacci);
        space();
        signed(factorials);
        line();
        row += 1;
    }
    0
}
