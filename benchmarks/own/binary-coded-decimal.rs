//! Sums and differences of decimal numbers that are kept with one digit to four bits, or one digit to a byte.
#![no_std]
#![no_main]

mod shared;

use shared::{in_base, line, number, say};

/// Adds two numbers of up to seven digits, all digits at once. Six more in each digit let a carry out of it become a
/// carry out of its four bits, and where none came out the six are taken away again.
fn add(a: u32, b: u32) -> u32 {
    let raised = a + 0x0666_6666;
    let sum = raised + b;
    let carries = sum ^ raised ^ b;
    let without_carry = !carries & 0x1111_1110;
    sum - (without_carry >> 2 | without_carry >> 3)
}

/// Adds what the second number lacks to ten million, and leaves out the digit that this carries into.
fn subtract(a: u32, b: u32) -> u32 {
    add(a, add(0x0999_9999 - b, 1)) & 0x0fff_ffff
}

fn packed(mut value: u32) -> u32 {
    let mut result = 0;
    let mut place = 0;
    while value > 0 {
        result |= value % 10 << place;
        value /= 10;
        place += 4;
    }
    result
}

/// One digit to a byte, for up to four digits.
fn unpacked(packed: u32) -> u32 {
    let pairs = (packed & 0xff00) << 8 | packed & 0x00ff;
    (pairs & 0x00f0_00f0) << 4 | pairs & 0x000f_000f
}

fn show(a: u32, sign: char, b: u32, result: u32) {
    in_base(a as u64, 16);
    shared::put(sign as u8);
    in_base(b as u64, 16);
    say!('=');
    in_base(result as u64, 16);
    say!(' ');
    in_base(unpacked(result) as u64, 16);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(0x19, '+', 1, add(0x19, 1));
    show(0x30, '-', 1, subtract(0x30, 1));
    show(0x99, '+', 1, add(0x99, 1));
    show(0x5274, '-', 0x1895, subtract(0x5274, 0x1895));
    let mut right = 0;
    let mut a = 0;
    while a < 1500 {
        let mut b = 0;
        while b < 1500 {
            right += (add(packed(a), packed(b)) == packed(a + b)) as u64;
            b += 1;
        }
        a += 1;
    }
    number(right);
    line();
    0
}
