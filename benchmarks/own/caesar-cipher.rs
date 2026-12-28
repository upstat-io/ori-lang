//! Moves every letter of a text by the same number of places in the alphabet, there and back again.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put};

fn moved(character: u8, places: u8) -> u8 {
    let first = if character >= b'a' && character <= b'z' {
        b'a'
    } else if character >= b'A' && character <= b'Z' {
        b'A'
    } else {
        return character;
    };
    first + (character - first + places) % 26
}

/// Writes a text as it is, in cipher, and turned back.
macro_rules! show {
    ($key:literal: $($character:literal)+) => {
        $(put($character as u8);)+
        line();
        $(put(moved($character as u8, $key));)+
        line();
        $(put(moved(moved($character as u8, $key), 26 - $key));)+
        line();
    };
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show!(2: 'H' 'I');
    show!(20: 'H' 'I');
    show!(3:
        'T' 'h' 'e' ' ' 'q' 'u' 'i' 'c' 'k' ' ' 'b' 'r' 'o' 'w' 'n' ' ' 'f' 'o' 'x' ' ' 'j' 'u' 'm' 'p' 's' ' '
        'o' 'v' 'e' 'r' ' ' 't' 'h' 'e' ' ' 'l' 'a' 'z' 'y' ' ' 'd' 'o' 'g' '.'
    );
    0
}
