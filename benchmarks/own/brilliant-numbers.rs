//! Products of two primes with the same number of digits: the first hundred, and for each power of ten up to a million
//! the first one that is not below it, with its position.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{digits, is_prime, smallest_factor};
use shared::{line, number, right, say};

fn is_brilliant(value: u64) -> bool {
    let factor = smallest_factor(value);
    let other = value / factor;
    digits(factor, 10) == digits(other, 10) && is_prime(other)
}

fn show_first_hundred() {
    let mut found = 0;
    let mut candidate = 2;
    while found < 100 {
        if is_brilliant(candidate) {
            found += 1;
            right(candidate, 5);
            if found % 10 == 0 {
                line();
            }
        }
        candidate += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show_first_hundred();
    let mut found = 0;
    let mut bound = 10;
    let mut candidate = 2;
    while bound <= 1_000_000 {
        if is_brilliant(candidate) {
            found += 1;
            if candidate >= bound {
                number(bound);
                say!(':' ' ');
                number(candidate);
                say!(' ' 'a' 't' ' ');
                number(found);
                line();
                bound *= 10;
            }
        }
        candidate += 1;
    }
    0
}
