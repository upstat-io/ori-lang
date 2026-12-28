//! Numbers that can be divided by the sum and the product of their digits, and by the digit that is left when either is
//! done again and again: the first fifty, and those between 1 and 1.2 million.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::digit_sum;
use shared::{line, number, right, space};

fn product(mut value: u64) -> u64 {
    let mut product = 1;
    while value > 0 && product > 0 {
        product *= value % 10;
        value /= 10;
    }
    product
}

fn is_dividuus(value: u64) -> bool {
    let product_of_digits = product(value);
    if product_of_digits == 0 || value % product_of_digits != 0 || value % digit_sum(value, 10) != 0 {
        return false;
    }
    let mut root = product_of_digits;
    while root > 9 {
        root = product(root);
    }
    // Repeating the sum of the digits leaves what a division by nine does, but nine instead of nothing.
    root > 0 && value % root == 0 && value % ((value - 1) % 9 + 1) == 0
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut found = 0;
    let mut value = 1;
    while found < 50 {
        if is_dividuus(value) {
            right(value, 6);
            found += 1;
            if found % 10 == 0 {
                line();
            }
        }
        value += 1;
    }
    value = 1_000_000;
    while value <= 1_200_000 {
        if is_dividuus(value) {
            number(value);
            space();
        }
        value += 1;
    }
    line();
    0
}
