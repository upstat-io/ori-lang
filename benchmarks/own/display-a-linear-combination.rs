//! Writes sums like 2*e(1) - e(3) from their factors, without the terms that are zero and without factors of one.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say};

fn term(factor: i64, index: u64, first: bool) {
    if first {
        if factor < 0 {
            put(b'-');
        }
    } else if factor < 0 {
        say!(' ' '-' ' ');
    } else {
        say!(' ' '+' ' ');
    }
    let size = if factor < 0 { -factor } else { factor };
    if size != 1 {
        number(size as u64);
        put(b'*');
    }
    say!('e' '(');
    number(index);
    put(b')');
}

/// Four factors, the last of which may stand for nothing, since zeros are left out.
fn show(a: i64, b: i64, c: i64, d: i64) {
    let mut first = true;
    let mut index = 1;
    while index <= 4 {
        let factor = if index == 1 {
            a
        } else if index == 2 {
            b
        } else if index == 3 {
            c
        } else {
            d
        };
        if factor != 0 {
            term(factor, index, first);
            first = false;
        }
        index += 1;
    }
    if first {
        put(b'0');
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(1, 2, 3, 0);
    show(0, 1, 2, 3);
    show(1, 0, 3, 4);
    show(1, 2, 0, 0);
    show(0, 0, 0, 0);
    show(0, 0, 0, 0);
    show(1, 1, 1, 0);
    show(-1, -1, -1, 0);
    show(-1, -2, 0, -3);
    show(-1, 0, 0, 0);
    0
}
