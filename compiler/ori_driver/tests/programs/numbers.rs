//! How numbers are written, and what becomes of them when they change their type.
#![no_std]
#![no_main]

mod shared;

use shared::{line, show};

macro_rules! casts {
    ($name:ident $from:ident) => {
        #[inline(never)]
        fn $name(value: $from) {
            show(value as i8 as i64);
            show(value as u8 as i64);
            show(value as i16 as i64);
            show(value as u16 as i64);
            show(value as i32 as i64);
            show(value as u32 as i64);
            show(value as i64);
            show(value as u64 as i64);
            show(value as isize as i64);
            show(value as usize as i64);
            line();
        }
    };
}

casts!(from_i8 i8);
casts!(from_u8 u8);
casts!(from_i16 i16);
casts!(from_u16 u16);
casts!(from_i32 i32);
casts!(from_u32 u32);
casts!(from_i64 i64);
casts!(from_u64 u64);

#[inline(never)]
fn from_char(character: char) {
    show(character as u8 as i64);
    show(character as u32 as i64);
    show(character as i16 as i64);
    show((character > 'M') as i64);
    show((character == 'é') as i64);
    line();
}

#[inline(never)]
fn many(a: i8, b: u16, c: i32, d: u64, e: bool, f: char, g: i16, h: u8, i: i64, j: u32, k: bool, l: i8) -> i64 {
    show(a as i64);
    show(b as i64);
    show(c as i64);
    show(d as i64);
    show(e as i64);
    show(f as i64);
    show(g as i64);
    show(h as i64);
    show(i);
    show(j as i64);
    show(k as i64);
    show(l as i64);
    line();
    if d == 0 {
        return a as i64 + l as i64;
    }
    // In another order, so that every one of them has to move.
    many(l, j as u16, i as i32, d - 1, k, h as char, b as i16, g as u8, c as i64, f as u32, e, a) + 1
}

#[inline(never)]
fn bits(a: u32, b: u32) {
    show((a & b | a ^ !b) as i64);
    show((a << 3 >> 5) as i64);
    show((a as i32 >> 7) as i64);
    show(-(b as i64));
    show((!(a as i8)) as i64);
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    from_i8(-128);
    from_i8(-1);
    from_i8(0x7f);
    from_u8(b'\xff');
    from_i16(-0x8000);
    from_i16(0o777);
    from_u16(0b1010_1010_1010_1010);
    from_i32(-2_147_483_648);
    from_i32(-129);
    from_u32(0xdead_beef);
    from_i64(-9_223_372_036_854_775_808);
    from_i64(1 << 40);
    from_u64(u64_max());
    from_char('A');
    from_char('é');
    from_char('\u{10ffff}');
    from_char('\n');
    show(many(-5, 60_000, -70_000, 6, true, 'z', -300, 200, -1 << 50, 4_000_000_000, false, 100));
    line();
    bits(0x9234_5678, 0x0f0f_0f0f);
    0
}

fn u64_max() -> u64 {
    18_446_744_073_709_551_615
}
