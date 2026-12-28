//! Numbers with an odd number of digits and a zero in the middle, but nowhere else: the first fifty of all of them, of
//! the primes, of those that are primes with and without the zero, and of the primes that read the same in both
//! directions. Then the first one of each kind above ten million, and its place among them.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{is_prime, power, reversed};
use shared::{line, number, right, say};

fn has_no_zero(mut value: u64) -> bool {
    while value > 0 {
        if value % 10 == 0 {
            return false;
        }
        value /= 10;
    }
    true
}

/// Whether a number that is given by its two halves is of a kind. The place is that of the zero.
fn is_of(kind: u32, left: u64, right: u64, place: u64) -> bool {
    let value = left * place * 10 + right;
    if kind == 0 {
        true
    } else if kind == 1 {
        is_prime(value)
    } else if kind == 2 {
        is_prime(value) && is_prime(left * place + right)
    } else {
        left == reversed(right, 10) && is_prime(value)
    }
}

/// Goes through all numbers of a kind, in order.
fn list(kind: u32) {
    let mut found = 0;
    let mut half = 0;
    loop {
        // Each half has this many digits, none of which is a zero.
        let place = power(10, half);
        let mut left = place / 10;
        while left < place || half == 0 {
            if has_no_zero(left) {
                let mut right_half = place / 10;
                while right_half < place || half == 0 {
                    if has_no_zero(right_half) && is_of(kind, left, right_half, place) {
                        let value = left * place * 10 + right_half;
                        found += 1;
                        if found <= 50 {
                            right(value, 8);
                            if found % 10 == 0 {
                                line();
                            }
                        }
                        if value > 10_000_000 {
                            number(value);
                            say!(' ' 'a' 't' ' ');
                            // Places are counted from 0.
                            number(found - 1);
                            line();
                            line();
                            return;
                        }
                    }
                    if half == 0 {
                        break;
                    }
                    right_half += 1;
                }
            }
            if half == 0 {
                break;
            }
            left += 1;
        }
        half += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut kind = 0;
    while kind < 4 {
        list(kind);
        kind += 1;
    }
    0
}
