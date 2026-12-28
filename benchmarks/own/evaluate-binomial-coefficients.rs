//! In how many ways 3 of 5 things can be chosen, all the larger numbers of this kind that fit into 64 bits for half of
//! an even number, and what all those with up to 60 things add up to.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

/// Every quotient is a whole number, since it is a binomial coefficient itself.
fn binomial(n: u64, k: u64) -> u64 {
    let mut result = 1;
    let mut taken = 1;
    while taken <= k {
        result = result * (n - k + taken) / taken;
        taken += 1;
    }
    result
}

fn show(n: u64, k: u64) {
    number(n);
    say!(' ');
    number(k);
    say!(':' ' ');
    number(binomial(n, k));
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(5, 3);
    show(40, 19);
    show(60, 30);
    show(62, 31);
    let mut sum = 0;
    let mut n = 0;
    while n <= 60 {
        let mut k = 0;
        while k <= n {
            sum += binomial(n, k);
            k += 1;
        }
        n += 1;
    }
    number(sum);
    line();
    0
}
