//! Euler's constant with 14 decimals: the sum of 1/k up to n less the logarithm of n, with the first corrections of
//! Euler's own formula, for n = 100,000. Numbers are held in units of 10^-18.
#![no_std]
#![no_main]

mod shared;

use shared::{line, say};

/// Twice the sum of 1/(k * m^k) for all odd k is the logarithm of (m + 1) / (m - 1).
fn logarithm_around(m: u64) -> u64 {
    let mut term = 1_000_000_000_000_000_000 / m;
    let mut sum = 0;
    let mut k = 1;
    while term > 0 {
        sum += term / k;
        term = term / m / m;
        k += 2;
    }
    2 * sum
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let one = 1_000_000_000_000_000_000;
    let n = 100_000;
    // The smallest terms come first and are kept with three more digits, whose sum is carried over.
    let mut sum = 0;
    let mut below = 0;
    let mut k = n;
    while k > 0 {
        sum += one / k;
        below += one % k * 1000 / k;
        k -= 1;
    }
    sum += below / 1000;
    // ln 2 = ln (4/3) + ln (3/2), and ln 5 = 2 ln 2 + ln (5/4).
    let of_two = logarithm_around(7) + logarithm_around(5);
    let of_five = 2 * of_two + logarithm_around(9);
    let value = sum - 5 * (of_two + of_five) - one / (2 * n) + one / (12 * n * n);
    say!('0' '.');
    let mut place = one / 10;
    let rounded = value + 5000;
    while place >= 10_000 {
        shared::put(b'0' + (rounded / place % 10) as u8);
        place /= 10;
    }
    line();
    0
}
