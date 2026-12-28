//! Spreads ones among zeros as evenly as Euclid's algorithm does: groups are joined two by two until those that are
//! left over are at most one. A group is a word of bits and its length.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, say};

fn repeat(rhythm: u64, group: u64, length: u32, mut times: u32) -> u64 {
    let mut rhythm = rhythm;
    while times > 0 {
        rhythm = rhythm << length | group;
        times -= 1;
    }
    rhythm
}

fn rhythm(ones: u32, all: u32) -> u64 {
    let mut group = 1;
    let mut length = 1;
    let mut times = ones;
    let mut other = 0;
    let mut other_length = 1;
    let mut other_times = all - ones;
    while other_times > 1 {
        let pairs = if times < other_times { times } else { other_times };
        let joined = group << other_length | other;
        let joined_length = length + other_length;
        // Whichever group there was more of is what is left over.
        if times > other_times {
            other = group;
            other_length = length;
            other_times = times - pairs;
        } else {
            other_times -= pairs;
        }
        group = joined;
        length = joined_length;
        times = pairs;
    }
    repeat(repeat(0, group, length, times), other, other_length, other_times)
}

fn show(ones: u32, all: u32) {
    number(ones as u64);
    say!(' ' 'o' 'f' ' ');
    number(all as u64);
    say!(':' ' ');
    let rhythm = rhythm(ones, all);
    let mut place = all;
    while place > 0 {
        place -= 1;
        number(rhythm >> place & 1);
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    show(5, 13);
    show(3, 8);
    show(5, 8);
    show(7, 16);
    show(4, 16);
    show(9, 24);
    0
}
