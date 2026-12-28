#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

/// The greatest common divisor.
fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let rest = a % b;
        a = b;
        b = rest;
    }
    a
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    gcd(1071, 462) as i32
}
