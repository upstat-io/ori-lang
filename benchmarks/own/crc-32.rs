//! The checksum that gzip and PNG use, bit by bit without a table: of a sentence, and of a million letters.
#![no_std]
#![no_main]

mod shared;

use shared::{in_base, line};

fn add(sum: u32, byte: u8) -> u32 {
    let mut sum = sum ^ byte as u32;
    let mut bit = 0;
    while bit < 8 {
        sum = if sum & 1 == 1 { sum >> 1 ^ 0xedb8_8320 } else { sum >> 1 };
        bit += 1;
    }
    sum
}

/// The checksum of these characters, which come one by one.
macro_rules! checksum {
    ($($character:literal)+) => {{
        let mut sum = 0xffff_ffff;
        $(sum = add(sum, $character as u8);)+
        !sum
    }};
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let sentence = checksum!(
        'T' 'h' 'e' ' ' 'q' 'u' 'i' 'c' 'k' ' ' 'b' 'r' 'o' 'w' 'n' ' ' 'f' 'o' 'x' ' ' 'j' 'u' 'm' 'p' 's' ' '
        'o' 'v' 'e' 'r' ' ' 't' 'h' 'e' ' ' 'l' 'a' 'z' 'y' ' ' 'd' 'o' 'g'
    );
    in_base(sentence as u64, 16);
    line();
    let mut sum = 0xffff_ffff;
    let mut letters = 0;
    while letters < 1_000_000 {
        sum = add(sum, b'a');
        letters += 1;
    }
    in_base(!sum as u64, 16);
    line();
    0
}
