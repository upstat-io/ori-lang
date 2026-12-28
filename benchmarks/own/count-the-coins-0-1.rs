//! In how many ways a sum can be paid with the coins at hand, each of which is used at most once: without looking at
//! their order, and with it.
#![no_std]
#![no_main]

mod shared;

use shared::{line, number, space};

/// The coins of a purse one after the other, and zero behind the last.
fn coin(purse: u32, index: u32) -> u32 {
    if purse == 0 {
        if index < 5 { index + 1 } else { 0 }
    } else if purse == 1 {
        if index < 7 { 0x54_3321_1 >> (index * 4) & 15 } else { 0 }
    } else if index < 5 {
        index + 1
    } else if index < 8 {
        5
    } else if index < 10 {
        15
    } else if index < 14 {
        10
    } else if index == 14 {
        25
    } else if index == 15 {
        100
    } else {
        0
    }
}

/// `orders` is in how many orders the coins taken so far can be put down: 1 if that does not matter.
fn ways(purse: u32, index: u32, left: u32, taken: u64, orders: u64, ordered: bool) -> u64 {
    if left == 0 {
        return orders;
    }
    let coin = coin(purse, index);
    if coin == 0 {
        return 0;
    }
    let without = ways(purse, index + 1, left, taken, orders, ordered);
    if coin > left {
        return without;
    }
    let more = if ordered { orders * (taken + 1) } else { orders };
    without + ways(purse, index + 1, left - coin, taken + 1, more, ordered)
}

fn report(purse: u32, sum: u32) {
    number(ways(purse, 0, sum, 0, 1, false));
    space();
    number(ways(purse, 0, sum, 0, 1, true));
    line();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    report(0, 6);
    report(1, 6);
    report(2, 40);
    0
}
