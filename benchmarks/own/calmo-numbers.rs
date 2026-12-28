//! Numbers below 1000 whose divisors, without one and the number itself, can be taken three at a time from the smallest
//! on so that each three add up to a prime and none is left over.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, number, space};

fn is_calmo(value: u64) -> bool {
    let mut taken = 0;
    let mut sum = 0;
    let mut divisor = 2;
    while divisor <= value / 2 {
        if value % divisor == 0 {
            taken += 1;
            sum += divisor;
            if taken % 3 == 0 {
                if !is_prime(sum) {
                    return false;
                }
                sum = 0;
            }
        }
        divisor += 1;
    }
    taken > 0 && taken % 3 == 0
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut candidate = 1;
    while candidate < 1000 {
        if is_calmo(candidate) {
            number(candidate);
            space();
        }
        candidate += 1;
    }
    line();
    0
}
