//! The hundred Eisenstein primes nearest to zero as complex numbers with four decimals. They have the form a + b * w,
//! where w is a third root of one, and their distance from zero, squared, is a * a - a * b + b * b.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{is_prime, square_root};
use shared::{line, number, put, say, space};

fn is_eisenstein_prime(a: i64, b: i64) -> bool {
    let size_a = if a < 0 { -a } else { a };
    let size_b = if b < 0 { -b } else { b };
    // A whole number times one of the six units.
    if a == 0 || b == 0 || a == b {
        let size = if size_a > size_b { size_a } else { size_b };
        return size % 3 == 2 && is_prime(size as u64);
    }
    is_prime((a * a - a * b + b * b) as u64)
}

/// A number of ten thousandths, with its sign in front.
fn decimal(value: i64) {
    put(if value < 0 { b'-' } else { b'+' });
    let size = if value < 0 { -value } else { value } as u64;
    number(size / 10_000);
    put(b'.');
    let mut place = 1000;
    while place > 0 {
        put(b'0' + (size / place % 10) as u8);
        place /= 10;
    }
}

/// Half of b times the root of three, rounded to ten thousandths.
fn imaginary(b: i64) -> i64 {
    let doubled = square_root((b * b) as u64 * 300_000_000);
    let half = (doubled as i64 + 1) / 2;
    if b < 0 { -half } else { half }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut norm = 1;
    while found < 100 {
        let mut a = -20;
        while a <= 20 && found < 100 {
            let mut b = -20;
            while b <= 20 && found < 100 {
                if a * a - a * b + b * b == norm && is_eisenstein_prime(a, b) {
                    decimal(10_000 * a - 5000 * b);
                    space();
                    decimal(imaginary(b));
                    say!('i');
                    found += 1;
                    if found % 4 == 0 {
                        line();
                    } else {
                        say!(' ' ' ');
                    }
                }
                b += 1;
            }
            a += 1;
        }
        norm += 1;
    }
    0
}
