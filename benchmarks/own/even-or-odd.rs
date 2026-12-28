//! Tells even numbers from odd ones in three ways: by the last bit, by the rest of a division, and by dividing and
//! multiplying again. Numbers below zero behave the same.
#![no_std]
#![no_main]

mod shared;

use shared::{line, say, signed};

fn is_odd_by_bit(value: i32) -> bool {
    value & 1 == 1
}

fn is_odd_by_rest(value: i32) -> bool {
    value % 2 != 0
}

fn is_odd_by_product(value: i32) -> bool {
    value / 2 * 2 != value
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut value = -5;
    while value <= 5 {
        signed(value as i64);
        if is_odd_by_bit(value) {
            say!(' ' 'o' 'd' 'd');
        } else {
            say!(' ' 'e' 'v' 'e' 'n');
        }
        line();
        value += 1;
    }
    let mut different = 0;
    value = -1_000_000;
    while value <= 1_000_000 {
        let odd = is_odd_by_bit(value);
        different += (odd != is_odd_by_rest(value) || odd != is_odd_by_product(value)) as i64;
        value += 1;
    }
    signed(different);
    line();
    0
}
