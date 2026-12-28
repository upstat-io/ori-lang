//! The expansions of (x - 1)^p, and the primes below 50, which are the p for which every coefficient but the first and
//! the last is a multiple of p.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say, signed, space};

/// What stands before x^k in (x - 1)^p.
fn coefficient(p: i64, k: i64) -> i64 {
    let mut value = 1;
    let mut step = 0;
    while step < k {
        value = value * (p - step) / (step + 1);
        step += 1;
    }
    if (p - k) % 2 == 0 { value } else { -value }
}

fn is_prime(p: i64) -> bool {
    let mut k = 1;
    while k < p {
        if coefficient(p, k) % p != 0 {
            return false;
        }
        k += 1;
    }
    p > 1
}

fn show(p: i64) {
    say!('(' 'x' ' ' '-' ' ' '1' ')' '^');
    signed(p);
    say!(' ' '=');
    let mut k = p;
    while k >= 0 {
        let coefficient = coefficient(p, k);
        space();
        if coefficient >= 0 {
            put(b'+');
        }
        signed(coefficient);
        say!('x' '^');
        signed(k);
        k -= 1;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut p = 0;
    while p <= 9 {
        show(p);
        p += 1;
    }
    let mut candidate = 0;
    while candidate < 50 {
        if is_prime(candidate) {
            number(candidate as u64);
            space();
        }
        candidate += 1;
    }
    line();
    0
}
