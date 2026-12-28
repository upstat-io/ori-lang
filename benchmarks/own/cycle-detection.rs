//! Finds with Brent's algorithm how long the cycle is that x * x + 1 runs into, and where it starts.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn next(x: u64, modulus: u64) -> u64 {
    (x * x + 1) % modulus
}

fn cycle_length(start: u64, modulus: u64) -> u64 {
    let mut limit = 1;
    let mut length = 1;
    let mut tortoise = start;
    let mut hare = next(start, modulus);
    while tortoise != hare {
        if length == limit {
            tortoise = hare;
            limit *= 2;
            length = 0;
        }
        hare = next(hare, modulus);
        length += 1;
    }
    length
}

/// Two runners that stay one cycle apart meet where the cycle starts.
fn cycle_start(start: u64, modulus: u64, length: u64) -> u64 {
    let mut ahead = start;
    let mut steps = 0;
    while steps < length {
        ahead = next(ahead, modulus);
        steps += 1;
    }
    let mut behind = start;
    let mut index = 0;
    while behind != ahead {
        behind = next(behind, modulus);
        ahead = next(ahead, modulus);
        index += 1;
    }
    index
}

fn report(start: u64, modulus: u64) {
    let length = cycle_length(start, modulus);
    say!('l' 'e' 'n' 'g' 't' 'h' ' ');
    number(length);
    say!(',' ' ' 's' 't' 'a' 'r' 't' ' ');
    number(cycle_start(start, modulus, length));
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut x = 3;
    let mut shown = 0;
    while shown < 41 {
        number(x);
        if shown < 40 {
            say!(',');
        }
        x = next(x, 255);
        shown += 1;
    }
    line();
    report(3, 255);
    // The primes just below 2^20, 2^24, 2^28 and 2^32: the longest cycles for which no square overflows.
    report(3, 1_048_573);
    report(3, 16_777_213);
    report(3, 268_435_399);
    report(3, 4_294_967_291);
    0
}
