//! Multiplies with nothing but halving, doubling and adding.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, right, say};

fn halve(value: u64) -> u64 {
    value >> 1
}

fn double(value: u64) -> u64 {
    value << 1
}

fn is_even(value: u64) -> bool {
    value & 1 == 0
}

fn product(mut a: u64, mut b: u64, shown: bool) -> u64 {
    let mut sum = 0;
    while a >= 1 {
        if !is_even(a) {
            sum += b;
        }
        if shown {
            right(a, 6);
            right(b, 6);
            if is_even(a) {
                say!(' ' 'x');
            }
            line();
        }
        a = halve(a);
        b = double(b);
    }
    sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    number(product(17, 34, true));
    line();
    // The sum of the products of all pairs of numbers up to 3000 is the square of the sum of these numbers.
    let mut sum = 0;
    let mut a = 1;
    while a <= 3000 {
        let mut b = 1;
        while b <= 3000 {
            sum += product(a, b, false);
            b += 1;
        }
        a += 1;
    }
    number(sum);
    line();
    0
}
