//! Numbers n for which k * n + 1 divides k^n + 1: the first fifty and the thousandth, for the even k from 2 to 10.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::power_modulo;
use shared::{line, number, right, say};

fn is_curzon(n: u64, k: u64) -> bool {
    let modulus = k * n + 1;
    power_modulo(k, n, modulus) + 1 == modulus
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut k = 2;
    while k <= 10 {
        say!('k' '=');
        number(k);
        line();
        let mut found = 0;
        let mut n = 0;
        while found < 1000 {
            n += 1;
            if is_curzon(n, k) {
                found += 1;
                if found <= 50 {
                    right(n, 5);
                    if found % 10 == 0 {
                        line();
                    }
                }
            }
        }
        right(n, 5);
        line();
        k += 2;
    }
    0
}
