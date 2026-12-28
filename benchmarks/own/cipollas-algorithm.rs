//! Square roots modulo a prime. Where a number has one, it is found by raising a + w to the power (p + 1) / 2, where the
//! square of w is a number that has no root itself.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

/// A product of two numbers below the modulus, which may have up to 63 bits: built from sums, so that nothing overflows.
fn product(a: u64, b: u64, modulus: u64) -> u64 {
    if a | b < 1 << 32 {
        return a * b % modulus;
    }
    let mut result = 0;
    let mut doubled = a;
    let mut left = b;
    while left > 0 {
        if left & 1 == 1 {
            result = (result + doubled) % modulus;
        }
        doubled = doubled * 2 % modulus;
        left >>= 1;
    }
    result
}

fn power(base: u64, mut exponent: u64, modulus: u64) -> u64 {
    let mut result = 1;
    let mut square = base % modulus;
    while exponent > 0 {
        if exponent & 1 == 1 {
            result = product(result, square, modulus);
        }
        square = product(square, square, modulus);
        exponent >>= 1;
    }
    result
}

fn has_root(value: u64, prime: u64) -> bool {
    power(value, (prime - 1) / 2, prime) == 1
}

/// Gives zero if there is no root.
fn root(value: u64, prime: u64) -> u64 {
    if !has_root(value, prime) {
        return 0;
    }
    let mut a = 0;
    let square = loop {
        a += 1;
        let candidate = (product(a, a, prime) + prime - value) % prime;
        if candidate == 0 {
            return a;
        }
        if !has_root(candidate, prime) {
            break candidate;
        }
    };
    // Numbers of the form x + y * w, as complex numbers have the form x + y * i.
    let mut x = 1;
    let mut y = 0;
    let mut base_x = a;
    let mut base_y = 1;
    let mut exponent = (prime + 1) / 2;
    while exponent > 0 {
        if exponent & 1 == 1 {
            let next = product(x, base_x, prime) + product(product(y, base_y, prime), square, prime);
            y = (product(x, base_y, prime) + product(y, base_x, prime)) % prime;
            x = next % prime;
        }
        let next = product(base_x, base_x, prime) + product(product(base_y, base_y, prime), square, prime);
        base_y = product(base_x, base_y, prime) * 2 % prime;
        base_x = next % prime;
        exponent >>= 1;
    }
    x
}

fn report(value: u64, prime: u64) {
    number(value);
    say!(' ' 'm' 'o' 'd' ' ');
    number(prime);
    say!(':' ' ');
    let root = root(value, prime);
    if root == 0 {
        say!('n' 'o' 'n' 'e');
    } else {
        let other = prime - root;
        number(if root < other { root } else { other });
        say!(' ');
        number(if root < other { other } else { root });
        if product(root, root, prime) != value {
            say!(' ' 'w' 'r' 'o' 'n' 'g');
        }
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(10, 13);
    report(56, 101);
    report(8218, 10_007);
    report(8219, 10_007);
    report(331_575, 1_000_003);
    report(665_165_880, 1_000_000_007);
    report(881_398_088_036, 1_000_000_000_039);
    let mut roots = 0;
    let mut sum = 0;
    let mut value = 1;
    while value < 10_007 {
        let root = root(value, 10_007);
        roots += (root > 0) as u64;
        sum += root * root % 10_007;
        value += 1;
    }
    number(roots);
    say!(' ');
    number(sum);
    line();
    0
}
