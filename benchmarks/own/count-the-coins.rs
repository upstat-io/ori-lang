//! In how many ways a dollar can be changed into quarters, dimes, nickels and pennies, and a thousand dollars into these
//! and half and whole dollars.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number};

/// Tries every number of quarters, dimes and nickels. The pennies are what is left.
fn ways_for_a_dollar() -> u64 {
    let mut ways = 0;
    let mut quarters = 0;
    while quarters <= 100 {
        let mut dimes = quarters;
        while dimes <= 100 {
            let mut nickels = dimes;
            while nickels <= 100 {
                ways += 1;
                nickels += 5;
            }
            dimes += 10;
        }
        quarters += 25;
    }
    ways
}

/// With pennies, nickels and dimes only. For each number of dimes there is a way for every number of nickels.
fn ways_with_small_coins(cents: u64) -> u64 {
    let nickels = cents / 5;
    let dimes = cents / 10;
    (dimes + 1) * (nickels + 1) - dimes * (dimes + 1)
}

fn ways_with_large_coins(cents: u64) -> u64 {
    let mut ways = 0;
    let mut left = 0;
    // What is left after the half and whole dollars is a multiple of 50.
    while left <= cents {
        let mut with_quarters = 0;
        let mut rest = left;
        loop {
            with_quarters += ways_with_small_coins(rest);
            if rest < 25 {
                break;
            }
            rest -= 25;
        }
        ways += ((cents - left) / 100 + 1) * with_quarters;
        left += 50;
    }
    ways
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    number(ways_for_a_dollar());
    line();
    number(ways_with_large_coins(100_000));
    line();
    0
}
