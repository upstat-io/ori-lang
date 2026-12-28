//! Whether the last digit of nine-character codes for securities fits the eight characters before it.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put, say};

fn value(character: u8) -> u32 {
    if character >= b'0' && character <= b'9' {
        (character - b'0') as u32
    } else if character >= b'A' && character <= b'Z' {
        (character - b'A') as u32 + 10
    } else if character == b'*' {
        36
    } else if character == b'@' {
        37
    } else {
        38
    }
}

/// What a character adds to the sum: its digits, after every second value has been doubled.
fn part(character: u8, factor: u32) -> u32 {
    let value = value(character) * factor;
    value / 10 + value % 10
}

fn check_digit(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8, h: u8) -> u8 {
    let odd = part(a, 1) + part(c, 1) + part(e, 1) + part(g, 1);
    let even = part(b, 2) + part(d, 2) + part(f, 2) + part(h, 2);
    b'0' + ((10 - (odd + even) % 10) % 10) as u8
}

fn report(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, g: u8, h: u8, last: u8) {
    put(a);
    put(b);
    put(c);
    put(d);
    put(e);
    put(f);
    put(g);
    put(h);
    put(last);
    if check_digit(a, b, c, d, e, f, g, h) == last {
        say!(' ' 'r' 'i' 'g' 'h' 't');
    } else {
        say!(' ' 'w' 'r' 'o' 'n' 'g');
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(b'0', b'3', b'7', b'8', b'3', b'3', b'1', b'0', b'0');
    report(b'1', b'7', b'2', b'7', b'5', b'R', b'1', b'0', b'2');
    report(b'3', b'8', b'2', b'5', b'9', b'P', b'5', b'0', b'8');
    report(b'5', b'9', b'4', b'9', b'1', b'8', b'1', b'0', b'4');
    report(b'6', b'8', b'3', b'8', b'9', b'X', b'1', b'0', b'6');
    report(b'6', b'8', b'3', b'8', b'9', b'X', b'1', b'0', b'5');
    0
}
