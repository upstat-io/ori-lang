//! What four quadrillion hamburgers and two milkshakes cost before tax, the tax, and both together. All in whole cents.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put};

fn show(cents: u64) {
    number(cents / 100);
    put(b'.');
    put(b'0' + (cents / 10 % 10) as u8);
    put(b'0' + (cents % 10) as u8);
    line();
}

/// The tax is given in hundredths of a percent. The price is taken in two parts, since its product with the rate has
/// more than 64 bits. Only the second part can leave a fraction of a cent, which is rounded.
fn tax(cents: u64, rate: u64) -> u64 {
    cents / 10_000 * rate + (cents % 10_000 * rate + 5000) / 10_000
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let price = 4_000_000_000_000_000 * 550 + 2 * 286;
    let tax = tax(price, 765);
    show(price);
    show(tax);
    show(price + tax);
    0
}
