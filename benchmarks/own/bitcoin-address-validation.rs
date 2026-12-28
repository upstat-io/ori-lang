//! Checks Bitcoin addresses: 25 bytes written in base 58, of which the last four are the beginning of a hash of those
//! before them. The hash is SHA-256, done twice. Then counts how many of all changes to two neighbouring characters go
//! unnoticed.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, put, say};

/// What a character stands for, or 58 if it stands for nothing, as 0, O, I and l do.
fn digit(character: u8) -> u64 {
    let digit = if character >= b'1' && character <= b'9' {
        character - b'1'
    } else if character >= b'A' && character <= b'H' {
        character - b'A' + 9
    } else if character >= b'J' && character <= b'N' {
        character - b'J' + 17
    } else if character >= b'P' && character <= b'Z' {
        character - b'P' + 22
    } else if character >= b'a' && character <= b'k' {
        character - b'a' + 33
    } else if character >= b'm' && character <= b'z' {
        character - b'm' + 44
    } else {
        58
    };
    digit as u64
}

fn turned(word: u32, places: u32) -> u32 {
    word >> places | word << (32 - places)
}

/// Adds words in 64 bits, where nothing is lost, and keeps the lower 32.
macro_rules! sum {
    ($($word:expr),+) => {
        (0 $(+ $word as u64)+) as u32
    };
}

/// One round for each constant and word. The eight variables move on by one place from round to round, which only
/// changes what they are called.
macro_rules! rounds {
    ($a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident;) => {};
    ($a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident; $k:literal $w:ident $($rest:tt)*) => {
        let choice = $e & $f ^ !$e & $g;
        let mixed = sum!($h, turned($e, 6) ^ turned($e, 11) ^ turned($e, 25), choice, $k, $w);
        let majority = $a & $b ^ $a & $c ^ $b & $c;
        $d = sum!($d, mixed);
        $h = sum!(mixed, turned($a, 2) ^ turned($a, 13) ^ turned($a, 22), majority);
        rounds!($h $a $b $c $d $e $f $g; $($rest)*);
    };
}

/// The next sixteen words, each from the one in its place and three others.
macro_rules! next_words {
    ($($w:ident $second:ident $tenth:ident $fifteenth:ident;)+) => {
        $($w = sum!(
            $w,
            turned($second, 7) ^ turned($second, 18) ^ $second >> 3,
            $tenth,
            turned($fifteenth, 17) ^ turned($fifteenth, 19) ^ $fifteenth >> 10
        );)+
    };
}

/// Puts the hash of a block of sixteen words in place of the first eight of them.
macro_rules! hash {
    ($w0:ident $w1:ident $w2:ident $w3:ident $w4:ident $w5:ident $w6:ident $w7:ident
     $w8:ident $w9:ident $w10:ident $w11:ident $w12:ident $w13:ident $w14:ident $w15:ident) => {
        let mut a: u32 = 0x6a09_e667;
        let mut b: u32 = 0xbb67_ae85;
        let mut c: u32 = 0x3c6e_f372;
        let mut d: u32 = 0xa54f_f53a;
        let mut e: u32 = 0x510e_527f;
        let mut f: u32 = 0x9b05_688c;
        let mut g: u32 = 0x1f83_d9ab;
        let mut h: u32 = 0x5be0_cd19;
        rounds!(a b c d e f g h;
            0x428a_2f98 $w0 0x7137_4491 $w1 0xb5c0_fbcf $w2 0xe9b5_dba5 $w3
            0x3956_c25b $w4 0x59f1_11f1 $w5 0x923f_82a4 $w6 0xab1c_5ed5 $w7
            0xd807_aa98 $w8 0x1283_5b01 $w9 0x2431_85be $w10 0x550c_7dc3 $w11
            0x72be_5d74 $w12 0x80de_b1fe $w13 0x9bdc_06a7 $w14 0xc19b_f174 $w15);
        hash!(next $w0 $w1 $w2 $w3 $w4 $w5 $w6 $w7 $w8 $w9 $w10 $w11 $w12 $w13 $w14 $w15);
        rounds!(a b c d e f g h;
            0xe49b_69c1 $w0 0xefbe_4786 $w1 0x0fc1_9dc6 $w2 0x240c_a1cc $w3
            0x2de9_2c6f $w4 0x4a74_84aa $w5 0x5cb0_a9dc $w6 0x76f9_88da $w7
            0x983e_5152 $w8 0xa831_c66d $w9 0xb003_27c8 $w10 0xbf59_7fc7 $w11
            0xc6e0_0bf3 $w12 0xd5a7_9147 $w13 0x06ca_6351 $w14 0x1429_2967 $w15);
        hash!(next $w0 $w1 $w2 $w3 $w4 $w5 $w6 $w7 $w8 $w9 $w10 $w11 $w12 $w13 $w14 $w15);
        rounds!(a b c d e f g h;
            0x27b7_0a85 $w0 0x2e1b_2138 $w1 0x4d2c_6dfc $w2 0x5338_0d13 $w3
            0x650a_7354 $w4 0x766a_0abb $w5 0x81c2_c92e $w6 0x9272_2c85 $w7
            0xa2bf_e8a1 $w8 0xa81a_664b $w9 0xc24b_8b70 $w10 0xc76c_51a3 $w11
            0xd192_e819 $w12 0xd699_0624 $w13 0xf40e_3585 $w14 0x106a_a070 $w15);
        hash!(next $w0 $w1 $w2 $w3 $w4 $w5 $w6 $w7 $w8 $w9 $w10 $w11 $w12 $w13 $w14 $w15);
        rounds!(a b c d e f g h;
            0x19a4_c116 $w0 0x1e37_6c08 $w1 0x2748_774c $w2 0x34b0_bcb5 $w3
            0x391c_0cb3 $w4 0x4ed8_aa4a $w5 0x5b9c_ca4f $w6 0x682e_6ff3 $w7
            0x748f_82ee $w8 0x78a5_636f $w9 0x84c8_7814 $w10 0x8cc7_0208 $w11
            0x90be_fffa $w12 0xa450_6ceb $w13 0xbef9_a3f7 $w14 0xc671_78f2 $w15);
        $w0 = sum!(a, 0x6a09_e667);
        $w1 = sum!(b, 0xbb67_ae85);
        $w2 = sum!(c, 0x3c6e_f372);
        $w3 = sum!(d, 0xa54f_f53a);
        $w4 = sum!(e, 0x510e_527f);
        $w5 = sum!(f, 0x9b05_688c);
        $w6 = sum!(g, 0x1f83_d9ab);
        $w7 = sum!(h, 0x5be0_cd19);
    };
    (next $w0:ident $w1:ident $w2:ident $w3:ident $w4:ident $w5:ident $w6:ident $w7:ident
     $w8:ident $w9:ident $w10:ident $w11:ident $w12:ident $w13:ident $w14:ident $w15:ident) => {
        next_words!(
            $w0 $w1 $w9 $w14; $w1 $w2 $w10 $w15; $w2 $w3 $w11 $w0; $w3 $w4 $w12 $w1;
            $w4 $w5 $w13 $w2; $w5 $w6 $w14 $w3; $w6 $w7 $w15 $w4; $w7 $w8 $w0 $w5;
            $w8 $w9 $w1 $w6; $w9 $w10 $w2 $w7; $w10 $w11 $w3 $w8; $w11 $w12 $w4 $w9;
            $w12 $w13 $w5 $w10; $w13 $w14 $w6 $w11; $w14 $w15 $w7 $w12; $w15 $w0 $w8 $w13;
        );
    };
}

/// The first four bytes of the double hash of 21 bytes. The last word holds one byte at its upper end.
#[allow(unused_assignments, reason = "only the first word of the second hash is of use")]
fn checksum(mut w0: u32, mut w1: u32, mut w2: u32, mut w3: u32, mut w4: u32, last: u32) -> u32 {
    // After the message there is a one, then zeros, and at the end its length in bits.
    let mut w5 = last | 0x0080_0000;
    let mut w6: u32 = 0;
    let mut w7: u32 = 0;
    let mut w8: u32 = 0;
    let mut w9: u32 = 0;
    let mut w10: u32 = 0;
    let mut w11: u32 = 0;
    let mut w12: u32 = 0;
    let mut w13: u32 = 0;
    let mut w14: u32 = 0;
    let mut w15: u32 = 21 * 8;
    hash!(w0 w1 w2 w3 w4 w5 w6 w7 w8 w9 w10 w11 w12 w13 w14 w15);
    w8 = 0x8000_0000;
    w9 = 0;
    w10 = 0;
    w11 = 0;
    w12 = 0;
    w13 = 0;
    w14 = 0;
    w15 = 32 * 8;
    hash!(w0 w1 w2 w3 w4 w5 w6 w7 w8 w9 w10 w11 w12 w13 w14 w15);
    w0
}

/// An address of 34 characters as four words with ten digits each and six bits for a digit, from the upper end on.
fn is_valid(first: u64, second: u64, third: u64, fourth: u64) -> bool {
    // The number in seven parts of 32 bits. 34 digits in base 58 always fit into 25 bytes.
    let mut n0 = 0;
    let mut n1 = 0;
    let mut n2 = 0;
    let mut n3 = 0;
    let mut n4 = 0;
    let mut n5 = 0;
    let mut n6 = 0;
    let mut index = 0;
    while index < 34 {
        let word = if index < 10 {
            first
        } else if index < 20 {
            second
        } else if index < 30 {
            third
        } else {
            fourth
        };
        let mut carry = word >> (54 - index % 10 * 6) & 63;
        if carry >= 58 {
            return false;
        }
        macro_rules! times_58_plus_carry {
            ($($part:ident)+) => {
                $(
                    carry += $part * 58;
                    $part = carry & 0xffff_ffff;
                    carry >>= 32;
                )+
            };
        }
        times_58_plus_carry!(n0 n1 n2 n3 n4 n5);
        n6 = n6 * 58 + carry;
        index += 1;
    }
    let version = n6;
    // The bytes before the checksum begin with the version, so each word takes bits from two parts.
    version == 0
        && checksum(
            (n5 >> 8) as u32,
            (n5 << 24 | n4 >> 8) as u32,
            (n4 << 24 | n3 >> 8) as u32,
            (n3 << 24 | n2 >> 8) as u32,
            (n2 << 24 | n1 >> 8) as u32,
            (n1 << 24) as u32,
        ) == n0 as u32
}

macro_rules! word {
    ($($character:literal)+) => {{
        let mut word = 0;
        let mut place = 60;
        $(
            place -= 6;
            word |= digit($character as u8) << place;
        )+
        word
    }};
}

macro_rules! report {
    ($($first:literal)+, $($second:literal)+, $($third:literal)+, $($fourth:literal)+) => {
        $(put($first as u8);)+
        $(put($second as u8);)+
        $(put($third as u8);)+
        $(put($fourth as u8);)+
        if is_valid(word!($($first)+), word!($($second)+), word!($($third)+), word!($($fourth)+)) {
            say!(' ' 'v' 'a' 'l' 'i' 'd');
        } else {
            say!(' ' 'i' 'n' 'v' 'a' 'l' 'i' 'd');
        }
        line();
    };
}

/// One of the four words, with another digit in it if the digit's place is in this word.
fn with_digit(word: u64, which: u64, index: u64, digit: u64) -> u64 {
    if index / 10 == which {
        let place = 54 - index % 10 * 6;
        word & !(63 << place) | digit << place
    } else {
        word
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report!('1' 'A' 'G' 'N' 'a' '1' '5' 'Z' 'Q' 'X', 'A' 'Z' 'U' 'g' 'F' 'i' 'q' 'J' '2' 'i',
        '7' 'Z' '2' 'D' 'P' 'U' '2' 'J' '6' 'h', 'W' '6' '2' 'i');
    report!('1' 'A' 'G' 'N' 'a' '1' '5' 'Z' 'Q' 'X', 'A' 'Z' 'U' 'g' 'F' 'i' 'q' 'J' '2' 'i',
        '7' 'Z' '2' 'D' 'P' 'U' '2' 'J' '6' 'h', 'W' '6' '2' 'j');
    report!('1' 'A' 'G' 'N' 'a' '1' '5' 'Z' 'Q' 'X', 'A' 'Z' 'U' 'g' 'F' 'i' 'q' 'J' '2' 'i',
        '7' 'Z' '2' 'D' 'P' 'U' '2' 'J' '6' 'h', 'W' '6' '2' 'l');
    report!('1' 'A' '1' 'z' 'P' '1' 'e' 'P' '5' 'Q', 'G' 'e' 'f' 'i' '2' 'D' 'M' 'P' 'T' 'f',
        'T' 'L' '5' 'S' 'L' 'm' 'v' '7' 'D' 'i', 'v' 'f' 'N' 'a');
    let first = word!('1' 'A' 'G' 'N' 'a' '1' '5' 'Z' 'Q' 'X');
    let second = word!('A' 'Z' 'U' 'g' 'F' 'i' 'q' 'J' '2' 'i');
    let third = word!('7' 'Z' '2' 'D' 'P' 'U' '2' 'J' '6' 'h');
    let fourth = word!('W' '6' '2' 'i');
    let mut tried = 0;
    let mut unnoticed = 0;
    let mut index = 0;
    while index < 33 {
        let mut one = 0;
        while one < 58 {
            let a = with_digit(first, 0, index, one);
            let b = with_digit(second, 1, index, one);
            let c = with_digit(third, 2, index, one);
            let d = with_digit(fourth, 3, index, one);
            let mut other = 0;
            while other < 58 {
                let e = with_digit(a, 0, index + 1, other);
                let f = with_digit(b, 1, index + 1, other);
                let g = with_digit(c, 2, index + 1, other);
                let h = with_digit(d, 3, index + 1, other);
                if e != first || f != second || g != third || h != fourth {
                    tried += 1;
                    unnoticed += is_valid(e, f, g, h) as u64;
                }
                other += 1;
            }
            one += 1;
        }
        index += 1;
    }
    number(unnoticed);
    say!(' ' 'o' 'f' ' ');
    number(tried);
    line();
    0
}
