//! Whether two numbers have no divisor in common but one, for five pairs, and for how many of all pairs of numbers up to
//! 3,000 that is so.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

/// Euclid's algorithm. Both numbers may be given in either order.
fn are_coprime(a: u32, b: u32) -> bool {
    if b == 0 { a == 1 } else { are_coprime(b, a % b) }
}

fn report(a: u32, b: u32) {
    number(a as u64);
    say!(' ');
    number(b as u64);
    if are_coprime(a, b) {
        say!(' ' 'y' 'e' 's');
    } else {
        say!(' ' 'n' 'o');
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(21, 15);
    report(17, 23);
    report(36, 12);
    report(18, 29);
    report(60, 15);
    let mut pairs = 0;
    let mut a = 1;
    while a <= 3000 {
        let mut b = 1;
        while b <= a {
            pairs += are_coprime(a, b) as u64;
            b += 1;
        }
        a += 1;
    }
    number(pairs);
    line();
    0
}
