//! Element, animal and side of years in the Chinese calendar, and their place in its cycle of sixty.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn element(index: u32) {
    if index == 0 {
        say!('W' 'o' 'o' 'd');
    } else if index == 1 {
        say!('F' 'i' 'r' 'e');
    } else if index == 2 {
        say!('E' 'a' 'r' 't' 'h');
    } else if index == 3 {
        say!('M' 'e' 't' 'a' 'l');
    } else {
        say!('W' 'a' 't' 'e' 'r');
    }
}

fn animal(index: u32) {
    if index == 0 {
        say!('R' 'a' 't');
    } else if index == 1 {
        say!('O' 'x');
    } else if index == 2 {
        say!('T' 'i' 'g' 'e' 'r');
    } else if index == 3 {
        say!('R' 'a' 'b' 'b' 'i' 't');
    } else if index == 4 {
        say!('D' 'r' 'a' 'g' 'o' 'n');
    } else if index == 5 {
        say!('S' 'n' 'a' 'k' 'e');
    } else if index == 6 {
        say!('H' 'o' 'r' 's' 'e');
    } else if index == 7 {
        say!('G' 'o' 'a' 't');
    } else if index == 8 {
        say!('M' 'o' 'n' 'k' 'e' 'y');
    } else if index == 9 {
        say!('R' 'o' 'o' 's' 't' 'e' 'r');
    } else if index == 10 {
        say!('D' 'o' 'g');
    } else {
        say!('P' 'i' 'g');
    }
}

fn show(year: u32) {
    // The year 4 began a cycle, as 1984 did.
    let place = (year - 4) % 60;
    number(year as u64);
    say!(':' ' ');
    element(place % 10 / 2);
    say!(' ');
    animal(place % 12);
    if place % 2 == 0 {
        say!(' ' '(' 'y' 'a' 'n' 'g' ')' ' ');
    } else {
        say!(' ' '(' 'y' 'i' 'n' ')' ' ');
    }
    number(place as u64 + 1);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(1935);
    show(1938);
    show(1968);
    show(1972);
    show(1976);
    show(1984);
    show(1985);
    show(2017);
    show(2025);
    0
}
