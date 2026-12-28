//! The cosine by turning an arrow through ever smaller angles whose tangents are powers of a half, so that turning
//! takes nothing but shifts and sums. Numbers are held in units of 2^-58.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say, signed};

/// The angle whose tangent is one over a number, as the sum of a series.
fn inverse_tangent(over: i64) -> i64 {
    let mut term = (1 << 58) / over;
    let mut sum = 0;
    let mut divisor = 1;
    while term > 0 {
        sum += if divisor % 4 == 1 { term / divisor } else { -(term / divisor) };
        term = term / over / over;
        divisor += 2;
    }
    sum
}

/// The angle whose tangent is 2^-step.
fn angle(step: u32) -> i64 {
    // For the first angle the series would not end. It is the sum of two others.
    if step == 0 { inverse_tangent(2) + inverse_tangent(3) } else { inverse_tangent(1 << step) }
}

/// Every turn also makes the arrow longer, by the same factor for all angles. This is one over all of them together.
fn length() -> i64 {
    // Units of 2^-31, whose product still fits. One over the root of 1 + 4^-step for each step, which soon is one.
    let mut square = 1 << 58;
    let mut step = 0;
    while step < 29 {
        // Dividing by 1 + 4^-step is a series of shifts.
        let mut quotient = 0;
        let mut term = square;
        let mut sign = 1;
        while term > 0 && step > 0 {
            quotient += sign * term;
            sign = -sign;
            term >>= 2 * step;
        }
        square = if step == 0 { square / 2 } else { quotient };
        step += 1;
    }
    root(square)
}

/// The root of a number of units, digit by digit from the highest bit on.
fn root(square: i64) -> i64 {
    let mut root = 0;
    let mut rest = 0;
    let mut place = 58;
    let mut steps = 0;
    while steps < 58 {
        rest = rest << 2 | if place >= 2 { square >> (place - 2) & 3 } else { 0 };
        place -= 2;
        root <<= 1;
        if rest > root << 1 {
            rest -= root << 1 | 1;
            root |= 1;
        }
        steps += 1;
    }
    root
}

/// For angles in units, from minus nine to nine.
fn cosine(value: i64, length: i64) -> i64 {
    let half_circle = 4 * angle(0);
    let mut left = if value < 0 { -value } else { value };
    let mut sign = 1;
    while left > half_circle / 2 {
        left -= half_circle;
        sign = -sign;
    }
    let mut x = length;
    let mut y = 0;
    let mut step = 0;
    while step < 58 {
        let turned_x = x >> step;
        let turned_y = y >> step;
        if left >= 0 {
            left -= angle(step);
            x -= turned_y;
            y += turned_x;
        } else {
            left += angle(step);
            x += turned_y;
            y -= turned_x;
        }
        step += 1;
    }
    sign * x
}

/// With fourteen decimals.
fn show(units: i64) {
    put(if units < 0 { b'-' } else { b' ' });
    // Half a unit of the last place, so that cutting off rounds.
    let size = if units < 0 { -units } else { units } as u64 + (1_u64 << 57) / 100_000_000_000_000;
    number(size >> 58);
    put(b'.');
    let mut rest = size & ((1 << 58) - 1);
    let mut places = 0;
    while places < 14 {
        rest *= 10;
        put(b'0' + (rest >> 58) as u8);
        rest &= (1 << 58) - 1;
        places += 1;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let one = 1 << 58;
    let length = length();
    show(cosine(-9 * one, length));
    show(cosine(0, length));
    show(cosine(3 * one / 2, length));
    show(cosine(6 * one, length));
    // The cosines of all hundredths up to nine, with their squares rounded to six places.
    let mut sum = 0;
    let mut hundredths = -900;
    while hundredths <= 900 {
        let cosine = cosine(one / 100 * hundredths, length) >> 28;
        sum += (cosine * cosine >> 30) / 1024;
        hundredths += 1;
    }
    say!('s' 'u' 'm' ' ');
    signed(sum >> 20);
    line();
    0
}
