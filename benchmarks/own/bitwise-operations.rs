//! And, or, exclusive or, not, shifts and rotations, on numbers of every size, with and without a sign.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, signed, space};

fn show_signed(value: i64) {
    signed(value);
    space();
}

fn show(value: u64) {
    number(value);
    space();
}

/// Shifting a number without a sign to the right fills up with zeros, with a sign it repeats the sign.
fn bytes(a: i8, b: i8) {
    let by = b as u32 % 8;
    show_signed((a & b) as i64);
    show_signed((a | b) as i64);
    show_signed((a ^ b) as i64);
    show_signed(!a as i64);
    show_signed((a << by) as i64);
    show_signed((a >> by) as i64);
    show((a as u8 >> by) as u64);
    show((a as u8) as u64);
    line();
}

fn rotated_left(value: u8, by: u8) -> u8 {
    value << by | value >> (8 - by)
}

fn halves(a: i16, b: i16) {
    let by = b as u32 % 16;
    show_signed((a & b) as i64);
    show_signed((a | b) as i64);
    show_signed((a ^ b) as i64);
    show_signed(!a as i64);
    show_signed((a << by) as i64);
    show_signed((a >> by) as i64);
    show((a as u16 >> by) as u64);
    show((a as u16) as u64);
    line();
}

fn words(a: i32, b: i32) {
    let by = b as u32 % 32;
    let bits = a as u32;
    show_signed((a & b) as i64);
    show_signed((a | b) as i64);
    show_signed((a ^ b) as i64);
    show_signed(!a as i64);
    show_signed((a << by) as i64);
    show_signed((a >> by) as i64);
    show((bits >> by) as u64);
    show((bits << by | bits >> (32 - by)) as u64);
    show((bits >> by | bits << (32 - by)) as u64);
    line();
}

fn doubles(a: i64, b: i64) {
    let by = b as u32 % 64;
    let bits = a as u64;
    show_signed(a & b);
    show_signed(a | b);
    show_signed(a ^ b);
    show_signed(!a);
    show_signed(a << by);
    show_signed(a >> by);
    show(bits >> by);
    show(bits << by | bits >> (64 - by));
    show(bits >> by | bits << (64 - by));
    line();
}

/// The operators that change a variable in place.
fn in_place(start: usize) -> usize {
    let mut value = start;
    value &= 0xffff_0000_ffff;
    value |= 0x10_0001;
    value ^= 0x1111;
    value <<= 7;
    value >>= 3;
    value
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    bytes(-86, 3);
    bytes(127, -1);
    halves(-21846, 5);
    halves(32767, -4);
    words(255, 5);
    words(-255, 5);
    words(-2_147_483_648, 31);
    doubles(255, 5);
    doubles(-6_148_914_691_236_517_206, 33);
    doubles(-1, 63);
    show(rotated_left(0b1000_0001, 1) as u64);
    show(rotated_left(0b0001_1000, 5) as u64);
    show(in_place(0x1234_5678_9abc) as u64);
    show((!0usize >> 60) as u64);
    show_signed((-1isize ^ 6) as i64);
    line();
    0
}
