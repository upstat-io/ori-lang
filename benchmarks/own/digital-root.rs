//! Adds up the digits of a number until one is left, and counts how often that takes.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::digit_sum;
use shared::{in_base, line, number, say};

fn report(value: u64, base: u64) {
    let mut root = value;
    let mut persistence = 0;
    while root >= base {
        root = digit_sum(root, base);
        persistence += 1;
    }
    in_base(value, base);
    say!(' ' 'i' 'n' ' ' 'b' 'a' 's' 'e' ' ');
    number(base);
    say!(':' ' ' 'p' 'e' 'r' 's' 'i' 's' 't' 'e' 'n' 'c' 'e' ' ');
    number(persistence);
    say!(',' ' ' 'r' 'o' 'o' 't' ' ');
    in_base(root, base);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(627_615, 10);
    report(39_390, 10);
    report(588_225, 10);
    report(393_900_588_225, 10);
    report(0, 10);
    report(199, 10);
    report(1_999_999_999_999_999_999, 10);
    report(393_900_588_225, 2);
    report(393_900_588_225, 16);
    report(0xffff_ffff_ffff_ffff, 36);
    0
}
