//! The sum of a number's divisors without one and the number itself: for the first 37 numbers. It is zero for primes,
//! which are counted with it, and one less than the number for perfect numbers, which are found with it.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn chowla(value: u32) -> u32 {
    let mut sum = 0;
    let mut divisor = 2;
    while divisor * divisor <= value {
        if value % divisor == 0 {
            let other = value / divisor;
            sum += divisor;
            if other != divisor {
                sum += other;
            }
        }
        divisor += 1;
    }
    sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut value = 1;
    while value <= 37 {
        number(value as u64);
        say!(' ');
        number(chowla(value) as u64);
        line();
        value += 1;
    }
    let mut primes = 0;
    let mut bound = 100;
    let mut value = 2;
    while value <= 100_000 {
        let sum = chowla(value);
        if sum == 0 {
            primes += 1;
        } else if sum == value - 1 {
            number(value as u64);
            say!(' ' 'i' 's' ' ' 'p' 'e' 'r' 'f' 'e' 'c' 't');
            line();
        }
        if value == bound {
            number(primes);
            say!(' ' 'p' 'r' 'i' 'm' 'e' 's' ' ' 'u' 'p' ' ' 't' 'o' ' ');
            number(bound as u64);
            line();
            bound *= 10;
        }
        value += 1;
    }
    0
}
