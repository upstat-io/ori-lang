//! Numbers that hold each of their prime factors at least twice and still are no power of another number: the first 50,
//! the first 20 whose totient is such a number too, and how many there are with 2 to 6 digits.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::greatest_common_divisor;
use shared::{line, number, say, space};

fn is_achilles(value: u32) -> bool {
    let mut left = value;
    let mut common = 0;
    let mut factor = 2;
    while factor * factor <= left {
        let mut exponent = 0;
        while left % factor == 0 {
            left /= factor;
            exponent += 1;
        }
        if exponent == 1 {
            return false;
        }
        // The number is a power if all of its exponents have a divisor in common.
        common = greatest_common_divisor(common, exponent);
        factor += 1;
    }
    left == 1 && common == 1
}

fn totient(value: u32) -> u32 {
    let mut left = value;
    let mut result = value;
    let mut factor = 2;
    while left > 1 {
        if left % factor == 0 {
            result -= result / factor;
            while left % factor == 0 {
                left /= factor;
            }
        }
        factor += 1;
    }
    result
}

/// Writes the first numbers of this kind.
fn first(count: u32, strong: bool) {
    let mut found = 0;
    let mut candidate = 1;
    while found < count {
        if is_achilles(candidate) && (!strong || is_achilles(totient(candidate))) {
            number(candidate as u64);
            space();
            found += 1;
        }
        candidate += 1;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    first(50, false);
    first(20, true);
    let mut digits = 2;
    let mut candidate = 10;
    while digits <= 6 {
        let start = candidate;
        let mut count = 0;
        while candidate < start * 10 {
            count += is_achilles(candidate) as u32;
            candidate += 1;
        }
        number(digits);
        say!(' ' 'd' 'i' 'g' 'i' 't' 's' ':' ' ');
        number(count as u64);
        line();
        digits += 1;
    }
    0
}
