//! The longest run of consecutive primes that add up to a prime, among the primes below 100 and below 2,000.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{is_prime, next_prime};
use shared::{line, number, put, say};

fn show_longest(limit: u64) {
    let mut best_first = 0;
    let mut best_length = 0;
    let mut best_sum = 0;
    let mut first = 2;
    while first < limit {
        let mut sum = 0;
        let mut length = 0;
        let mut last = first;
        while last < limit {
            sum += last;
            length += 1;
            if length > best_length && is_prime(sum) {
                best_first = first;
                best_length = length;
                best_sum = sum;
            }
            last = next_prime(last);
        }
        first = next_prime(first);
    }
    number(best_length);
    say!(' ' 'f' 'r' 'o' 'm' ' ');
    number(best_first);
    say!(' ' 'a' 'd' 'd' ' ' 'u' 'p' ' ' 't' 'o' ' ');
    number(best_sum);
    line();
    if best_length < 30 {
        let mut prime = best_first;
        let mut shown = 0;
        while shown < best_length {
            if shown > 0 {
                put(b'+');
            }
            number(prime);
            prime = next_prime(prime);
            shown += 1;
        }
        line();
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show_longest(100);
    show_longest(2_000);
    0
}
