//! How many of the numbers from 1 to 20,000 are deficient, perfect and abundant: whether their proper divisors add up to
//! less than the number, to the number itself or to more.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn proper_divisor_sum(of: u32) -> u32 {
    let mut sum = 0;
    let mut divisor = 1;
    while divisor <= of / 2 {
        if of % divisor == 0 {
            sum += divisor;
        }
        divisor += 1;
    }
    sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut deficient = 0;
    let mut perfect = 0;
    let mut abundant = 0;
    let mut candidate = 1;
    while candidate <= 20_000 {
        let sum = proper_divisor_sum(candidate);
        if sum < candidate {
            deficient += 1;
        } else if sum == candidate {
            perfect += 1;
        } else {
            abundant += 1;
        }
        candidate += 1;
    }
    say!('d' 'e' 'f' 'i' 'c' 'i' 'e' 'n' 't' ' ');
    number(deficient);
    line();
    say!('p' 'e' 'r' 'f' 'e' 'c' 't' ' ');
    number(perfect);
    line();
    say!('a' 'b' 'u' 'n' 'd' 'a' 'n' 't' ' ');
    number(abundant);
    line();
    0
}
