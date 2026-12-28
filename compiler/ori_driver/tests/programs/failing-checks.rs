//! Every check that arithmetic makes, just before and just after it fails. Each sum runs in a process of its own. If a
//! check fails, that process ends before it has written anything.
#![no_std]
#![no_main]

mod shared;

use shared::{line, may_fail, show, survived};

macro_rules! attempt {
    ($sum:expr) => {
        if may_fail() {
            show($sum as i64);
            survived();
        }
    };
}

macro_rules! sums {
    ($name:ident $type:ident) => {
        // The compiler must not know the numbers, or it refuses what would fail.
        #[inline(never)]
        fn $name(a: $type, b: $type, by: u32) {
            attempt!(a + b);
            attempt!(a - b);
            attempt!(a * b);
            attempt!(a / b);
            attempt!(a % b);
            attempt!(a << by);
            attempt!(a >> by);
            attempt!({
                let mut c = a;
                c += b;
                c -= 1;
                c *= 2;
                c
            });
            line();
        }
    };
}

sums!(sums_i8 i8);
sums!(sums_i16 i16);
sums!(sums_i32 i32);
sums!(sums_i64 i64);
sums!(sums_isize isize);
sums!(sums_u8 u8);
sums!(sums_u16 u16);
sums!(sums_u32 u32);
sums!(sums_u64 u64);
sums!(sums_usize usize);

macro_rules! negatives {
    ($name:ident $type:ident) => {
        #[inline(never)]
        fn $name(a: $type) {
            attempt!(-a);
            attempt!(-(a + 1));
        }
    };
}

negatives!(negative_i8 i8);
negatives!(negative_i16 i16);
negatives!(negative_i32 i32);
negatives!(negative_i64 i64);

/// Numbers that are written out. The compiler could know what fails here, and leaves it to the program.
#[allow(arithmetic_overflow, unconditional_panic)]
fn known() {
    attempt!(-(-127i8));
    attempt!(-(-128i8));
    attempt!(-(-32768i16));
    attempt!(-(-2147483648i32));
    attempt!(-(-9223372036854775808i64));
    attempt!(-(-9223372036854775808isize));
    attempt!(- - -128i8);
    attempt!(-{ -128i8 });
    attempt!(-(5));
    attempt!(-128i8 / -1);
    attempt!(-128i8 % -(1));
    attempt!(1 << 31);
    attempt!(1 << 32);
    attempt!(1 >> -1);
    attempt!(255u8 + 1);
    line();
}

macro_rules! edges {
    ($sums:ident $type:ident $min:expr, $max:expr) => {
        $sums($max, 0, 0);
        $sums($max, 1, 7);
        $sums($max - 1, 1, 8);
        $sums($max / 2, 2, 15);
        $sums($max / 2 + 1, 2, 16);
        $sums($min, 1, 31);
        $sums($min + 1, 1, 32);
        $sums($min, $max, 63);
        $sums($max, $max, 64);
        $sums(!0, $min, 4_000_000_000);
        // For types with a sign this is the smallest number divided by minus one.
        $sums($min, !0, 1);
    };
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    edges!(sums_i8 i8 -128, 127);
    edges!(sums_i16 i16 -32768, 32767);
    edges!(sums_i32 i32 -2147483648, 2147483647);
    edges!(sums_i64 i64 -9223372036854775808, 9223372036854775807);
    edges!(sums_isize isize -9223372036854775808, 9223372036854775807);
    edges!(sums_u8 u8 0, 255);
    edges!(sums_u16 u16 0, 65535);
    edges!(sums_u32 u32 0, 4294967295);
    edges!(sums_u64 u64 0, 18446744073709551615);
    edges!(sums_usize usize 0, 18446744073709551615);
    negative_i8(-128);
    negative_i8(127);
    negative_i16(-32768);
    negative_i32(-2147483648);
    negative_i32(0);
    negative_i64(-9223372036854775808);
    known();
    0
}
