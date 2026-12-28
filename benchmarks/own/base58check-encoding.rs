//! Numbers of up to 192 bits in base 58, with the digits that Bitcoin uses.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put};

fn digit(value: u64) -> u8 {
    let value = value as u8;
    if value < 9 {
        b'1' + value
    } else if value < 17 {
        b'A' + value - 9
    } else if value < 22 {
        b'J' + value - 17
    } else if value < 33 {
        b'P' + value - 22
    } else if value < 44 {
        b'a' + value - 33
    } else {
        b'm' + value - 44
    }
}

/// Six parts of 32 bits, the highest first. Divides them by 58, one after the other, and shows the rest after what
/// comes in front of it.
fn show(mut a: u64, mut b: u64, mut c: u64, mut d: u64, mut e: u64, mut f: u64) {
    let mut rest = 0;
    macro_rules! divide {
        ($($part:ident)+) => {
            $(
                rest = rest << 32 | $part;
                $part = rest / 58;
                rest %= 58;
            )+
        };
    }
    divide!(a b c d e f);
    if a | b | c | d | e | f != 0 {
        show(a, b, c, d, e, f);
    }
    put(digit(rest));
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(0x0109_6677, 0x6006_953d, 0x5567_439e, 0x5e39_f86a, 0x0d27_3bee, 0xd619_67f6);
    line();
    show(0, 0, 0, 0, 0, 0x61);
    line();
    show(0, 0, 0, 0, 0, 0x62_6262);
    line();
    show(0, 0, 0, 0, 0, 0x63_6363);
    line();
    show(0, 0x7369_6d70, 0x6c79_2061, 0x206c_6f6e, 0x6720_7374, 0x7269_6e67);
    line();
    show(0, 0, 0, 0, 0x51, 0x6b6f_cd0f);
    line();
    show(0, 0, 0, 0xbf, 0x4f89_001e, 0x6702_74dd);
    line();
    show(0, 0, 0, 0, 0, 0x572e_4794);
    line();
    show(0, 0, 0, 0xecac, 0x89ca_d939, 0x23c0_2321);
    line();
    show(0, 0, 0, 0, 0, 0x10c8_511e);
    line();
    0
}
