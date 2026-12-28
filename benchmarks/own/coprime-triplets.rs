//! Each number is the smallest one that has not come up yet and has no divisor in common with either of the two before
//! it, until one is not below 50. The numbers that have come up are the bits of a word.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::greatest_common_divisor;
use shared::{line, number, space};

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let mut before = 1;
    let mut last = 2;
    let mut used: u64 = 0b110;
    let mut found = 2;
    number(before);
    space();
    number(last);
    space();
    loop {
        let mut next = 3;
        while used >> next & 1 == 1
            || greatest_common_divisor(next, last) > 1
            || greatest_common_divisor(next, before) > 1
        {
            next += 1;
        }
        if next >= 50 {
            break;
        }
        number(next);
        space();
        used |= 1 << next;
        before = last;
        last = next;
        found += 1;
    }
    line();
    number(found);
    line();
    0
}
