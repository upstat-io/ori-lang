//! Numbers in which every digit differs from the next by one: in the bases 2 to 16, those from the (4 * base)th to the
//! (6 * base)th, and in base 10 those with four digits and those from 100 to 130 million.
#![no_std]
#![no_main]

mod shared;

use shared::{in_base, line, number, say, space};

fn is_esthetic(value: u32, base: u32) -> bool {
    let mut digit = value % base;
    let mut left = value / base;
    while left > 0 {
        let next = left % base;
        if next != digit + 1 && digit != next + 1 {
            return false;
        }
        digit = next;
        left /= base;
    }
    true
}

fn between(low: u32, high: u32) {
    let mut found = 0;
    let mut candidate = low;
    while candidate <= high {
        if is_esthetic(candidate, 10) {
            number(candidate as u64);
            space();
            found += 1;
        }
        candidate += 1;
    }
    line();
    number(found);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut base = 2;
    while base <= 16 {
        say!('b' 'a' 's' 'e' ' ');
        number(base as u64);
        say!(':');
        let mut index = 0;
        let mut candidate = 0;
        while index < base * 6 {
            candidate += 1;
            if is_esthetic(candidate, base) {
                index += 1;
                if index >= base * 4 {
                    space();
                    in_base(candidate as u64, base as u64);
                }
            }
        }
        line();
        base += 1;
    }
    between(1_000, 9_999);
    between(100_000_000, 130_000_000);
    0
}
