//! Products of two different primes that both leave 3 when they are divided by 4: the first 50, the 26,828th and the
//! 100,000th.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, right};

fn is_blum(value: u32) -> bool {
    let mut factor = 3;
    while value % factor != 0 {
        factor += 2;
        if factor * factor > value {
            return false;
        }
    }
    // The first factor to be found is a prime. What is left must be a larger one.
    let other = value / factor;
    if factor % 4 != 3 || other % 4 != 3 || other <= factor {
        return false;
    }
    let mut divisor = factor;
    while divisor * divisor <= other {
        if other % divisor == 0 {
            return false;
        }
        divisor += 2;
    }
    true
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut candidate = 9;
    while found < 100_000 {
        // Such a product leaves 1 when it is divided by 4.
        candidate += 4;
        if !is_blum(candidate) {
            continue;
        }
        found += 1;
        if found <= 50 {
            right(candidate as u64, 4);
            if found % 10 == 0 {
                line();
            }
        } else if found == 26_828 || found == 100_000 {
            number(candidate as u64);
            line();
        }
    }
    0
}
