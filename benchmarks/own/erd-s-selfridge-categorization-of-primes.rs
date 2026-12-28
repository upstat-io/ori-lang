//! Sorts primes by the prime factors of the number after them: category 1 has only 2 and 3 there, and every other prime
//! belongs one above the highest category among its factors. The first 200 primes, and how the first 30,000 spread.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{next_prime, smallest_factor};
use shared::{line, number, right, say};

fn category(prime: u64) -> u64 {
    let mut left = prime + 1;
    let mut highest = 0;
    while left > 1 {
        let factor = smallest_factor(left);
        if factor > 3 {
            let category = category(factor);
            if category > highest {
                highest = category;
            }
        }
        left /= factor;
    }
    highest + 1
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut wanted = 1;
    while wanted <= 6 {
        number(wanted);
        say!(':');
        line();
        let mut found = 0;
        let mut shown = 0;
        let mut prime = 2;
        while found < 200 {
            if category(prime) == wanted {
                right(prime, 5);
                shown += 1;
                if shown % 15 == 0 {
                    line();
                }
            }
            prime = next_prime(prime);
            found += 1;
        }
        if shown % 15 != 0 {
            line();
        }
        wanted += 1;
    }
    // Four categories to a word, with 16 bits for the number of primes in each.
    let mut low: u64 = 0;
    let mut middle: u64 = 0;
    let mut high: u64 = 0;
    let mut prime = 2;
    let mut found = 0;
    while found < 30_000 {
        let category = category(prime) - 1;
        let one = 1 << (category % 4 * 16);
        if category < 4 {
            low += one;
        } else if category < 8 {
            middle += one;
        } else {
            high += one;
        }
        prime = next_prime(prime);
        found += 1;
    }
    let mut index = 0;
    while index < 12 {
        let word = if index < 4 {
            low
        } else if index < 8 {
            middle
        } else {
            high
        };
        right(index + 1, 2);
        right(word >> (index % 4 * 16) & 0xffff, 6);
        line();
        index += 1;
    }
    0
}
