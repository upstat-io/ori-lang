//! Numbers in base 3 with the digits minus one, zero and one, written `-`, `0` and `+`. Each digit takes two bits of a
//! word, 01 for `+` and 10 for `-`, so a word holds 32 of them. Sums and products work on the digits themselves.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put, say, signed, space};

fn digit(of: u64, place: u32) -> i8 {
    let bits = of >> (2 * place) & 3;
    (bits & 1) as i8 - (bits >> 1) as i8
}

fn with_digit(digit: i8, place: u32) -> u64 {
    let bits = if digit < 0 { 2 } else { digit as u64 };
    bits << (2 * place)
}

fn negated(value: u64) -> u64 {
    let pluses = value & 0x5555_5555_5555_5555;
    let minuses = value & 0xaaaa_aaaa_aaaa_aaaa;
    pluses << 1 | minuses >> 1
}

fn sum(a: u64, b: u64) -> u64 {
    let mut result = 0;
    let mut carry = 0;
    let mut place = 0;
    while place < 32 {
        let mut here = digit(a, place) + digit(b, place) + carry;
        carry = 0;
        if here > 1 {
            here -= 3;
            carry = 1;
        } else if here < -1 {
            here += 3;
            carry = -1;
        }
        result |= with_digit(here, place);
        place += 1;
    }
    result
}

fn product(a: u64, b: u64) -> u64 {
    let mut result = 0;
    let mut place = 0;
    while place < 32 {
        let digit = digit(b, place);
        if digit != 0 {
            let moved = a << (2 * place);
            result = sum(result, if digit > 0 { moved } else { negated(moved) });
        }
        place += 1;
    }
    result
}

fn from_number(mut value: i64) -> u64 {
    let mut result = 0;
    let mut place = 0;
    while value != 0 {
        let mut digit = value % 3;
        if digit > 1 {
            digit -= 3;
        } else if digit < -1 {
            digit += 3;
        }
        result |= with_digit(digit as i8, place);
        value = (value - digit) / 3;
        place += 1;
    }
    result
}

fn to_number(value: u64) -> i64 {
    let mut result = 0;
    let mut place = 32;
    while place > 0 {
        place -= 1;
        result = result * 3 + digit(value, place) as i64;
    }
    result
}

/// Reads digits as they are written, one character after the other.
macro_rules! ternary {
    ($($character:literal)+) => {{
        let mut value = 0;
        $(value = value << 2 | with_digit(if $character == '+' { 1 } else if $character == '-' { -1 } else { 0 }, 0);)+
        value
    }};
}

fn show(name: u8, value: u64) {
    put(name);
    say!(' ' '=' ' ');
    let mut place = 31;
    while place > 0 && digit(value, place) == 0 {
        place -= 1;
    }
    loop {
        let digit = digit(value, place);
        if digit == 0 {
            put(b'0');
        } else {
            put(if digit > 0 { b'+' } else { b'-' });
        }
        if place == 0 {
            break;
        }
        place -= 1;
    }
    space();
    signed(to_number(value));
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let a = ternary!('+' '-' '0' '+' '+' '0' '+');
    let b = from_number(-436);
    let c = ternary!('+' '-' '+' '+' '-');
    show(b'a', a);
    show(b'b', b);
    show(b'c', c);
    show(b'd', product(a, sum(b, negated(c))));
    // The digits must give the same as the machine's own numbers.
    let mut wrong: i64 = 0;
    let mut x = -200;
    while x <= 200 {
        let mut y = -200;
        while y <= 200 {
            let ternary = product(from_number(x), from_number(y));
            wrong += (to_number(ternary) != x * y) as i64;
            y += 1;
        }
        x += 1;
    }
    signed(wrong);
    line();
    0
}
