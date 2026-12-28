//! The Data Encryption Standard: encrypts two blocks, and then one block 3,000 times over, and turns that back.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put, say};

/// Builds a number from the bits of another. Each place says which bit comes next, counted from 1 at the upper end.
macro_rules! bits {
    ($from:expr, $width:literal: $($place:literal)+) => {{
        let from: u64 = $from;
        let mut to = 0;
        $(to = to << 1 | from >> ($width - $place) & 1;)+
        to
    }};
}

/// Replaces six bits by four, with the help of one of eight tables. Each row of a table holds sixteen values.
fn replaced(table: u32, bits: u64) -> u64 {
    let row = bits >> 4 & 2 | bits & 1;
    macro_rules! row {
        ($first:literal $second:literal $third:literal $fourth:literal) => {
            if row == 0 {
                $first
            } else if row == 1 {
                $second
            } else if row == 2 {
                $third
            } else {
                $fourth
            }
        };
    }
    let values = if table == 0 {
        row!(0xe4d1_2fb8_3a6c_5907 0x0f74_e2d1_a6cb_9538 0x41e8_d62b_fc97_3a50 0xfc82_4917_5b3e_a06d)
    } else if table == 1 {
        row!(0xf18e_6b34_972d_c05a 0x3d47_f28e_c01a_69b5 0x0e7b_a4d1_58c6_932f 0xd8a1_3f42_b67c_05e9)
    } else if table == 2 {
        row!(0xa09e_63f5_1dc7_b428 0xd709_346a_285e_cbf1 0xd649_8f30_b12c_5ae7 0x1ad0_6987_4fe3_b52c)
    } else if table == 3 {
        row!(0x7de3_069a_1285_bc4f 0xd8b5_6f03_472c_1ae9 0xa690_cb7d_f13e_5284 0x3f06_a1d8_945b_c72e)
    } else if table == 4 {
        row!(0x2c41_7ab6_853f_d0e9 0xeb2c_47d1_50fa_3986 0x421b_ad78_f9c5_630e 0xb8c7_1e2d_6f09_a453)
    } else if table == 5 {
        row!(0xc1af_9268_0d34_e75b 0xaf42_7c95_61de_0b38 0x9ef5_28c3_704a_1db6 0x432c_95fa_be17_608d)
    } else if table == 6 {
        row!(0x4b2e_f08d_3c97_5a61 0xd0b7_491a_e35c_2f86 0x14bd_c37e_af68_0592 0x6bd8_14a7_950f_e23c)
    } else {
        row!(0xd284_6fb1_a93e_50c7 0x1fd8_a374_c56b_0e92 0x7b41_9ce2_06ad_f358 0x21e7_4a8d_fc90_356b)
    };
    values >> (60 - (bits >> 1 & 15) * 4) & 15
}

/// Mixes half a block with a key of 48 bits.
fn mixed(half: u64, key: u64) -> u64 {
    let wide = key
        ^ bits!(half, 32: 32 1 2 3 4 5 4 5 6 7 8 9 8 9 10 11 12 13 12 13 14 15 16 17
            16 17 18 19 20 21 20 21 22 23 24 25 24 25 26 27 28 29 28 29 30 31 32 1);
    let mut narrow = 0;
    let mut table = 0;
    while table < 8 {
        narrow = narrow << 4 | replaced(table, wide >> (42 - table * 6) & 63);
        table += 1;
    }
    bits!(narrow, 32: 16 7 20 21 29 12 28 17 1 15 23 26 5 18 31 10 2 8 24 14 32 27 3 9 19 13 30 6 22 11 4 25)
}

/// Turns a number of 28 bits around in a circle.
fn turned(half: u64, places: u32) -> u64 {
    (half << places | half >> (28 - places)) & 0x0fff_ffff
}

/// Turning back takes the same steps with the keys in the opposite order.
fn crypt(block: u64, key: u64, back: bool) -> u64 {
    let chosen = bits!(key, 64: 57 49 41 33 25 17 9 1 58 50 42 34 26 18 10 2 59 51 43 35 27 19 11 3 60 52 44 36
        63 55 47 39 31 23 15 7 62 54 46 38 30 22 14 6 61 53 45 37 29 21 13 5 28 20 12 4);
    let mut c = chosen >> 28;
    let mut d = chosen & 0x0fff_ffff;
    let block = bits!(block, 64: 58 50 42 34 26 18 10 2 60 52 44 36 28 20 12 4 62 54 46 38 30 22 14 6 64 56 48 40 32 24 16 8
        57 49 41 33 25 17 9 1 59 51 43 35 27 19 11 3 61 53 45 37 29 21 13 5 63 55 47 39 31 23 15 7);
    let mut left = block >> 32;
    let mut right = block & 0xffff_ffff;
    let mut round = 0;
    while round < 16 {
        let step = if back { 16 - round } else { round };
        let places = if step == 0 || step == 1 || step == 8 || step == 15 { 1 } else { 2 };
        // The sixteen turns add up to a whole circle, so the last key is the one that is made without a turn.
        if !back {
            c = turned(c, places);
            d = turned(d, places);
        } else if round > 0 {
            c = turned(c, 28 - places);
            d = turned(d, 28 - places);
        }
        let key = bits!(c << 28 | d, 56: 14 17 11 24 1 5 3 28 15 6 21 10 23 19 12 4 26 8 16 7 27 20 13 2
            41 52 31 37 47 55 30 40 51 45 33 48 44 49 39 56 34 53 46 42 50 36 29 32);
        let next = left ^ mixed(right, key);
        left = right;
        right = next;
        round += 1;
    }
    bits!(right << 32 | left, 64: 40 8 48 16 56 24 64 32 39 7 47 15 55 23 63 31 38 6 46 14 54 22 62 30 37 5 45 13 53 21 61 29
        36 4 44 12 52 20 60 28 35 3 43 11 51 19 59 27 34 2 42 10 50 18 58 26 33 1 41 9 49 17 57 25)
}

fn show(block: u64) {
    let mut place = 64;
    while place > 0 {
        place -= 4;
        let digit = (block >> place & 15) as u8;
        put(if digit < 10 { b'0' + digit } else { b'A' + digit - 10 });
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let key = 0x0e32_9232_ea6d_0d73;
    let message = 0x8787_8787_8787_8787;
    show(crypt(message, key, false));
    line();
    // A message whose length is a multiple of eight bytes gets eight more, each of which says how many there are.
    show(crypt(message, key, false));
    show(crypt(0x0808_0808_0808_0808, key, false));
    line();
    show(crypt(0x0123_4567_89ab_cdef, 0x1334_5779_9bbc_dff1, false));
    line();
    let mut block = message;
    let mut times = 0;
    while times < 3000 {
        block = crypt(block, key, false);
        times += 1;
    }
    show(block);
    while times > 0 {
        block = crypt(block, key, true);
        times -= 1;
    }
    say!(' ');
    show(block);
    line();
    0
}
