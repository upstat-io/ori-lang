//! Adding up the digits of a number, and those of the sum, leaves what a division by nine leaves. A number that is the
//! sum of the two halves of its square must therefore leave the same as its square. That is so for few numbers, and
//! those with the property are among them. The same works in base 17 with sixteen in place of nine.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::digit_sum;
use shared::{in_base, line, number, say, space};

/// Gives nine for multiples of nine, since only zero has no digit but zeros.
fn cast_out(value: u64, base: u64) -> u64 {
    let sum = digit_sum(value, base);
    if sum < base { sum } else { cast_out(sum, base) }
}

fn is_kaprekar(value: u64, base: u64) -> bool {
    let square = value * value;
    let mut place = base;
    while square / place > 0 || place == base {
        let low = square % place;
        if low > 0 && low + square / place == value {
            return true;
        }
        place *= base;
    }
    value == 1
}

fn report(limit: u64, base: u64) {
    let mut fitting = 0;
    let mut missed = 0;
    let mut value = 1;
    while value <= limit {
        let fits = cast_out(value, base) == cast_out(value * value, base);
        fitting += fits as u64;
        if is_kaprekar(value, base) {
            in_base(value, base);
            space();
            missed += !fits as u64;
        }
        value += 1;
    }
    line();
    number(fitting);
    say!(' ' 'o' 'f' ' ');
    number(limit);
    say!(' ' 'f' 'i' 't' ',' ' ');
    number(missed);
    say!(' ' 'm' 'i' 's' 's' 'e' 'd');
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    number(cast_out(318_682, 10));
    space();
    number(cast_out(101_558 + 217_124, 10));
    space();
    number(cast_out(101_558_217_124, 10));
    line();
    report(500_000, 10);
    report(100_000, 17);
    0
}
