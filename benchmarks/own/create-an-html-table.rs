//! A table for a web page: three columns with headings, four rows of numbers, and the number of each row in front.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say};

fn indent(depth: u32) {
    let mut left = depth;
    while left > 0 {
        say!(' ' ' ');
        left -= 1;
    }
}

/// An element with one letter or one number in it. The letters tell a heading from a cell.
macro_rules! cell {
    ($kind:literal, $content:expr) => {
        put(b'<');
        put(b't');
        put($kind);
        put(b'>');
        $content;
        put(b'<');
        put(b'/');
        put(b't');
        put($kind);
        put(b'>');
    };
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    say!('<' 't' 'a' 'b' 'l' 'e' '>');
    line();
    indent(1);
    say!('<' 't' 'r' '>');
    cell!(b'h', ());
    let mut letter = b'X';
    while letter <= b'Z' {
        cell!(b'h', put(letter));
        letter += 1;
    }
    say!('<' '/' 't' 'r' '>');
    line();
    let mut row = 1;
    while row <= 4 {
        indent(1);
        say!('<' 't' 'r' '>');
        cell!(b'h', number(row));
        let mut column = 1;
        while column <= 3 {
            cell!(b'd', number(row * 1000 + row * column * column * 37));
            column += 1;
        }
        say!('<' '/' 't' 'r' '>');
        line();
        row += 1;
    }
    say!('<' '/' 't' 'a' 'b' 'l' 'e' '>');
    line();
    0
}
