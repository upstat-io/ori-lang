//! Primes that are the difference of two neighbouring cubes: the first 200, and the 100,000th. The test for a prime is
//! that of Miller and Rabin, with bases that leave no doubt for numbers of this size.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put, space};

/// The product of two numbers of up to 41 bits, less all multiples of the modulus: the second factor is taken in two
/// parts, so that nothing has more than 64 bits.
fn product(a: u64, b: u64, modulus: u64) -> u64 {
    ((a * (b >> 21) % modulus << 21) + a * (b & 0x1f_ffff)) % modulus
}

fn power(base: u64, mut exponent: u64, modulus: u64) -> u64 {
    let mut result = 1;
    let mut square = base;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = product(result, square, modulus);
        }
        square = product(square, square, modulus);
        exponent >>= 1;
    }
    result
}

fn passes(base: u64, value: u64) -> bool {
    let mut odd = value - 1;
    let mut halvings = 0;
    while odd & 1 == 0 {
        odd >>= 1;
        halvings += 1;
    }
    let mut rest = power(base, odd, value);
    if rest == 1 {
        return true;
    }
    while halvings > 0 {
        if rest == value - 1 {
            return true;
        }
        rest = product(rest, rest, value);
        halvings -= 1;
    }
    false
}

/// These differences have no other prime factors than those that leave 1 when they are divided by 6.
fn is_prime(value: u64) -> bool {
    let mut factor = 7;
    while factor < 100 {
        if value % factor == 0 {
            return value == factor;
        }
        factor += 6;
    }
    passes(2, value) && passes(3, value) && passes(5, value) && passes(7, value) && passes(11, value)
}

fn digits(value: u64) -> u32 {
    if value < 10 { 1 } else { 1 + digits(value / 10) }
}

fn with_commas(value: u64) {
    if value >= 1000 {
        with_commas(value / 1000);
        put(b',');
        put(b'0' + (value / 100 % 10) as u8);
        put(b'0' + (value / 10 % 10) as u8);
    } else {
        if value >= 100 {
            put(b'0' + (value / 100) as u8);
        }
        if value >= 10 {
            put(b'0' + (value / 10 % 10) as u8);
        }
    }
    put(b'0' + (value % 10) as u8);
}

fn show(value: u64, width: u32) {
    let digits = digits(value);
    let mut written = digits + (digits - 1) / 3;
    while written < width {
        space();
        written += 1;
    }
    with_commas(value);
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut root = 1;
    loop {
        let difference = 3 * root * (root + 1) + 1;
        if is_prime(difference) {
            found += 1;
            if found <= 200 {
                show(difference, 10);
                if found % 10 == 0 {
                    line();
                }
            }
            if found == 100_000 {
                show(difference, 0);
                line();
                return 0;
            }
        }
        root += 1;
    }
}
