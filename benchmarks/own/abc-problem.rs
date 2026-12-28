//! Whether words can be spelled with twenty blocks that have a letter on two sides each. A block that is taken is a bit
//! in a word, and if the first block that fits a letter does not lead to the end, the next one is tried.
#![no_std]
#![no_main]

mod shared;

use shared::{line, put, say};

/// The two letters of a block, as 1 for A and so on, in five bits each.
fn block(index: u32) -> u32 {
    macro_rules! blocks {
        ($($first:literal $second:literal)+) => {{
            let mut at = 0;
            $(
                if at == index {
                    return ($first as u32 & 31) << 5 | $second as u32 & 31;
                }
                at += 1;
            )+
            at
        }};
    }
    blocks!('B' 'O' 'X' 'K' 'D' 'Q' 'C' 'P' 'N' 'A' 'G' 'T' 'R' 'E' 'T' 'G' 'Q' 'D' 'F' 'S'
        'J' 'W' 'H' 'U' 'V' 'I' 'A' 'N' 'O' 'B' 'E' 'R' 'F' 'S' 'L' 'Y' 'P' 'C' 'Z' 'M')
}

fn has(block: u32, letter: u32) -> bool {
    block >> 5 == letter || block & 31 == letter
}

/// The letters of a word are taken from the lower end on.
fn can_spell(word: u64, taken: u32) -> bool {
    if word == 0 {
        return true;
    }
    let mut index = 0;
    while index < 20 {
        if taken >> index & 1 == 0 && has(block(index), (word & 31) as u32) && can_spell(word >> 5, taken | 1 << index)
        {
            return true;
        }
        index += 1;
    }
    false
}

macro_rules! report {
    ($($letter:literal)+) => {
        let mut word: u64 = 0;
        let mut place = 0;
        $(
            put($letter as u8);
            word |= ($letter as u64 & 31) << place;
            place += 5;
        )+
        let _ = place;
        if can_spell(word, 0) {
            say!(' ' 't' 'r' 'u' 'e');
        } else {
            say!(' ' 'f' 'a' 'l' 's' 'e');
        }
        line();
    };
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report!('A');
    report!('B' 'A' 'R' 'K');
    report!('B' 'O' 'O' 'K');
    report!('T' 'R' 'E' 'A' 'T');
    report!('C' 'O' 'M' 'M' 'O' 'N');
    report!('S' 'Q' 'U' 'A' 'D');
    report!('C' 'o' 'n' 'f' 'u' 's' 'e');
    0
}
