//! Even numbers that are not the sum of two primes which each have another prime two away: all up to 5,000, also when 1
//! counts as a prime, and that there are no more of them up to 40,000.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, right};

fn is_twin(value: u64, with_one: bool) -> bool {
    if value == 1 {
        return with_one;
    }
    is_prime(value) && (is_prime(value + 2) || is_prime(value - 2) || with_one && value == 3)
}

fn is_sum(value: u64, with_one: bool) -> bool {
    let mut first = 1;
    while first <= value / 2 {
        if is_twin(first, with_one) && is_twin(value - first, with_one) {
            return true;
        }
        first += 2;
    }
    false
}

fn list(with_one: bool) {
    let mut found = 0;
    let mut last = 0;
    let mut value = 2;
    while value <= 40_000 {
        if !is_sum(value, with_one) {
            found += 1;
            last = value;
            if value <= 5000 {
                right(value, 5);
                if found % 10 == 0 {
                    line();
                }
            }
        }
        value += 2;
    }
    line();
    number(found);
    line();
    number(last);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    list(false);
    list(true);
    0
}
