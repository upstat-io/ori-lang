//! The first 25 numbers n that are no primes and yet divide the number of n - 1 ones, as all primes above 5 do.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{is_prime, power_modulo};
use shared::{line, number, space};

/// The number of n - 1 ones is (10^(n - 1) - 1) / 9, so 10^(n - 1) has to leave 1 when it is divided by 9n.
fn divides_the_ones(n: u64) -> bool {
    power_modulo(10, n - 1, 9 * n) == 1
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut n = 7;
    while found < 25 {
        if divides_the_ones(n) && !is_prime(n) {
            number(n);
            space();
            found += 1;
        }
        n += 2;
    }
    line();
    0
}
