//! Sum, difference, product, quotient, remainder and power of two whole numbers, for each combination of signs. The
//! quotient is rounded towards zero and the remainder has the sign of the first number. The last two columns are the
//! quotient that is rounded down and the remainder that goes with it.
#![no_std]
#![no_main]

mod shared;

use shared::{line, signed, space};

fn floor_quotient(a: i32, b: i32) -> i32 {
    let quotient = a / b;
    if a % b != 0 && (a < 0) != (b < 0) { quotient - 1 } else { quotient }
}

fn floor_remainder(a: i32, b: i32) -> i32 {
    a - floor_quotient(a, b) * b
}

/// Whole numbers have no power with a negative exponent, and 0 stands for that.
fn power(base: i32, exponent: i32) -> i32 {
    if exponent < 0 {
        0
    } else if exponent == 0 {
        1
    } else {
        base * power(base, exponent - 1)
    }
}

fn show(value: i32) {
    signed(value as i64);
    space();
}

fn report(a: i32, b: i32) {
    show(a);
    show(b);
    show(a + b);
    show(a - b);
    show(a * b);
    show(a / b);
    show(a % b);
    show(power(a, b));
    show(floor_quotient(a, b));
    show(floor_remainder(a, b));
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(17, 5);
    report(-17, 5);
    report(17, -5);
    report(-17, -5);
    report(20, 5);
    report(-20, 5);
    report(0, 7);
    report(-2, 31);
    report(-2_147_483_647, 1);
    0
}
