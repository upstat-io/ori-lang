//! Products of three primes that look like primes in Fermat's test, for a smallest prime of up to 61.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::is_prime;
use shared::{line, say, signed};

/// The remainder that is never negative.
fn modulo(value: i64, modulus: i64) -> i64 {
    let rest = value % modulus;
    if rest < 0 { rest + modulus } else { rest }
}

fn search(first: i64) {
    let mut h = 2;
    while h < first {
        let mut d = 0;
        while d < h + first - 1 {
            d += 1;
            if (h + first) * (first - 1) % d != 0 || modulo(-first * first, h) != d % h {
                continue;
            }
            let second = 1 + (first - 1) * (h + first) / d;
            if !is_prime(second as u64) {
                continue;
            }
            let third = 1 + first * second / h;
            if !is_prime(third as u64) || second * third % (first - 1) != 1 {
                continue;
            }
            signed(first);
            say!(' ' 'x' ' ');
            signed(second);
            say!(' ' 'x' ' ');
            signed(third);
            say!(' ' '=' ' ');
            signed(first * second * third);
            line();
        }
        h += 1;
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut first = 3;
    while first <= 61 {
        if is_prime(first as u64) {
            search(first);
        }
        first += 2;
    }
    0
}
