//! In how many ways some of n things can be chosen, with and without their order: exactly for small numbers, and for
//! large ones with 15 digits and a power of ten.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::greatest_common_divisor;
use shared::{line, number, put, say};

fn permutations(n: u64, k: u64) -> u64 {
    let mut result = 1;
    let mut factor = n - k + 1;
    while factor <= n {
        result *= factor;
        factor += 1;
    }
    result
}

fn combinations(n: u64, k: u64) -> u64 {
    let mut result = 1;
    let mut taken = 1;
    while taken <= k {
        // Dividing first keeps the numbers small. What the result cannot be divided by, the factor can.
        let common = greatest_common_divisor(result, taken);
        result = result / common * ((n - k + taken) / (taken / common));
        taken += 1;
    }
    result
}

fn head(letter: u8, n: u64, k: u64) {
    put(letter);
    say!('(');
    number(n);
    say!(',' ' ');
    number(k);
    say!(')' ' ' '=' ' ');
}

/// Like the exact ones, but on a number of 15 digits and an exponent.
fn show_large(n: u64, k: u64, ordered: bool) {
    let mut digits = 100_000_000_000_000;
    let mut exponent = 0;
    let mut taken = 1;
    while taken <= k {
        // For factors of up to 18,000 the product fits into 64 bits.
        digits *= n - k + taken;
        while digits >= 1_000_000_000_000_000 {
            digits = (digits + 5) / 10;
            exponent += 1;
        }
        if !ordered {
            digits = digits * 1000 / taken;
            exponent -= 3;
            while digits >= 1_000_000_000_000_000 {
                digits = (digits + 5) / 10;
                exponent += 1;
            }
        }
        taken += 1;
    }
    while digits >= 1_000_000_000 {
        digits = (digits + 5) / 10;
        exponent += 1;
    }
    head(if ordered { b'P' } else { b'C' }, n, k);
    number(digits / 100_000_000);
    put(b'.');
    let mut place = 10_000_000;
    while place > 0 {
        put(b'0' + (digits / place % 10) as u8);
        place /= 10;
    }
    say!('e');
    number((exponent - 6) as u64);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut n = 1;
    while n <= 12 {
        head(b'P', n, n / 3);
        number(permutations(n, n / 3));
        line();
        n += 1;
    }
    n = 10;
    while n <= 60 {
        head(b'C', n, n / 2);
        number(combinations(n, n / 2));
        line();
        n += 10;
    }
    show_large(1000, 337, true);
    show_large(5000, 2500, true);
    show_large(15_000, 5000, true);
    show_large(15_000, 15_000, true);
    show_large(1000, 500, false);
    show_large(900, 300, false);
    0
}
