//! Numbers whose type is written nowhere. It comes from the operators that they are used with.
#![no_std]
#![no_main]

mod shared;

use shared::{line, show};

/// Each number without a type gets that of `one` here. All its bits are set, so half of it shows its size and whether it
/// has a sign.
macro_rules! inferred {
    ($name:ident $type:ident) => {
        #[inline(never)]
        fn $name(one: $type) {
            let by_sum = !0;
            show((by_sum >> 1) as i64);
            show((by_sum / 2 + one) as i64);

            let by_comparison = !0;
            show((by_comparison >> 1) as i64);
            show((one < by_comparison) as i64);

            let mut by_assignment = !0;
            by_assignment >>= 1;
            by_assignment ^= one;
            show(by_assignment as i64);

            let by_another = !0;
            let other = by_another & 0x55;
            show((by_another >> 1) as i64);
            show((other | one) as i64);

            let later;
            later = !0;
            show((one == later) as i64);
            show((later >> 1) as i64);
            line();
        }
    };
}

inferred!(as_i8 i8);
inferred!(as_u8 u8);
inferred!(as_i16 i16);
inferred!(as_u16 u16);
inferred!(as_i32 i32);
inferred!(as_u32 u32);
inferred!(as_i64 i64);
inferred!(as_u64 u64);
inferred!(as_isize isize);
inferred!(as_usize usize);

/// How far something is shifted says nothing about its type, and the other way round.
#[inline(never)]
fn shifted(byte: u8, long: i64) {
    let all = !0;
    show((all << byte >> 1) as i64);
    let two = 2;
    show(long << two);
    show((!two >> 1) as i64);
    let by_both = !0;
    show(long >> (by_both + byte / 255 + 1));
    show((by_both >> 1) as i64);
    line();
}

#[inline(never)]
fn compared(flag: bool, letter: char) -> bool {
    let is_small = letter >= 'a';
    let is_early = letter < 'n';
    let mut result = is_small == is_early;
    result ^= flag;
    result |= !is_small & (flag != is_early);
    show(result as i64);
    result
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    as_i8(1);
    as_u8(1);
    as_i16(1);
    as_u16(1);
    as_i32(1);
    as_u32(1);
    as_i64(1);
    as_u64(1);
    as_isize(1);
    as_usize(1);
    shifted(4, -77);
    let mut count = 0;
    count += compared(true, 'x') as i32;
    count += compared(false, 'x') as i32;
    count += compared(true, 'c') as i32;
    count += compared(false, 'C') as i32;
    line();
    count
}
