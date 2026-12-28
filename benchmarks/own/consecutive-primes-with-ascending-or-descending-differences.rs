//! The longest runs of consecutive primes below a million whose differences only grow, or only shrink.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::next_prime;
use shared::{line, number, space};

fn show_longest(growing: bool) {
    let mut best_first = 0;
    let mut best_length = 0;
    let mut first = 2;
    let mut length = 1;
    let mut last = 2;
    let mut difference = 0;
    loop {
        let next = next_prime(last);
        if next >= 1_000_000 {
            break;
        }
        let new = next - last;
        if length > 1 && (if growing { new > difference } else { new < difference }) || length == 1 {
            length += 1;
        } else {
            // The last two primes begin a run of their own.
            first = last;
            length = 2;
        }
        if length > best_length {
            best_first = first;
            best_length = length;
        }
        difference = new;
        last = next;
    }
    let mut prime = best_first;
    while best_length > 0 {
        number(prime);
        space();
        prime = next_prime(prime);
        best_length -= 1;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show_longest(true);
    show_longest(false);
    0
}
