//! How likely it is that nine dice with four faces show more than six with six, and that five with ten faces show more
//! than six with seven: as fractions, from the number of ways to throw each sum, and in decimals.
#![no_std]
#![no_main]

mod shared;

use shared::numbers::{greatest_common_divisor, power};
use shared::{line, number, put, say};

/// In how many ways that many dice show this sum.
fn ways(dice: u32, faces: u32, sum: u32) -> u64 {
    if dice == 0 {
        return (sum == 0) as u64;
    }
    let mut found = 0;
    let mut face = 1;
    while face <= faces && face <= sum {
        found += ways(dice - 1, faces, sum - face);
        face += 1;
    }
    found
}

fn report(dice: u32, faces: u32, other_dice: u32, other_faces: u32) {
    let mut wins = 0;
    // The ways in which the other player has less than the sum.
    let mut less = 0;
    let mut sum = 1;
    while sum <= dice * faces {
        wins += ways(dice, faces, sum) * less;
        less += ways(other_dice, other_faces, sum);
        sum += 1;
    }
    let all = power(faces as u64, dice as u64) * power(other_faces as u64, other_dice as u64);
    let common = greatest_common_divisor(wins, all);
    number(wins / common);
    say!(' ' '/' ' ');
    number(all / common);
    say!(' ' '=' ' ' '0' '.');
    let mut rest = wins;
    let mut places = 0;
    while places < 15 {
        rest *= 10;
        put(b'0' + (rest / all) as u8);
        rest %= all;
        places += 1;
    }
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(9, 4, 6, 6);
    report(5, 10, 6, 7);
    0
}
