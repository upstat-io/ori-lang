//! How much a character of 1223334444 tells, in bits. The logarithms are found bit by bit, by squaring.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put};

/// The logarithm to the base of two, in units of 2^-40.
fn logarithm(value: u64) -> u64 {
    // The number is brought between one and two, in units of 2^-31.
    let mut whole = 0;
    while value >> whole > 1 {
        whole += 1;
    }
    let mut scaled = value << 31 >> whole;
    let mut result = whole;
    let mut bits = 0;
    while bits < 40 {
        scaled = scaled * scaled >> 31;
        result <<= 1;
        if scaled >= 1 << 32 {
            scaled >>= 1;
            result |= 1;
        }
        bits += 1;
    }
    result
}

/// How often a digit comes in a number.
fn occurrences(mut text: u64, digit: u64) -> u64 {
    let mut found = 0;
    while text > 0 {
        found += (text % 10 == digit) as u64;
        text /= 10;
    }
    found
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let text = 1_223_334_444;
    let mut length = 0;
    let mut weighted = 0;
    let mut digit = 0;
    while digit < 10 {
        let count = occurrences(text, digit);
        if count > 0 {
            length += count;
            weighted += count * logarithm(count);
        }
        digit += 1;
    }
    let entropy = logarithm(length) - weighted / length;
    number(entropy >> 40);
    put(b'.');
    let mut rest = entropy & 0xff_ffff_ffff;
    let mut places = 0;
    while places < 6 {
        rest *= 10;
        put(b'0' + (rest >> 40) as u8);
        rest &= 0xff_ffff_ffff;
        places += 1;
    }
    line();
    0
}
