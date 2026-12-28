//! Operators on numbers where more than the language itself has a say.
#![no_std]
#![no_main]

use core::ops::{Add, Mul};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

/// What a function demands goes before what is known anyway.
fn demanded<T>(number: u32) -> u32
where
    u32: Add<T, Output = u32>,
{
    number + 1
}

fn demanded_of_another<T: Add<u32, Output = u32>>(other: T, number: u32) -> u32 {
    other + (number + 1u8)
}

trait Size {
    fn size(self) -> u32;
}

impl<T: Copy> Size for T
where
    u32: Mul<T, Output = u32>,
{
    fn size(self) -> u32 {
        2 * 3 * self
    }
}

struct Own;

/// Now there are two things to compare a `u32` with. There is still one for a `u16`.
impl PartialEq<Own> for u32 {
    fn eq(&self, _: &Own) -> bool {
        true
    }
}

fn below_zero(one: u16, other: u32) -> bool {
    one == -5 || other == -5 || -5 == one || -5 == other
}

/// Only this says what a `bool` with something added to it is.
impl Add<Own> for bool {
    type Output = u8;
    fn add(self, _: Own) -> u8 {
        1u32
    }
}

fn more_than_true(flag: bool) -> u8 {
    flag + true + (flag + Own)
}

/// What stands on the right is wrong by itself.
fn wrong_inside(number: u32, flag: bool) -> bool {
    let sum = number + wrong_inside(number);
    let both = flag & (number < sum + missing);
    let any = flag | (number < flag);
    both ^ any ^ (1 < 'a')
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let numbers = [0u8; 1 + 2u32];
    0
}
