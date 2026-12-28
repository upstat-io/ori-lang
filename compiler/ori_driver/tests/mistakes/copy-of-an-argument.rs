//! A variable that starts with the value of an argument is none itself.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn copy(of: i32) -> i32 {
    let copy = of;
    copy = 3;
    copy
}

fn from_a_block(of: i32) -> i32 {
    let copy = { of };
    copy = 3;
    copy
}

fn in_parentheses(of: i32) -> i32 {
    let copy = (of);
    copy = 3;
    copy
}

fn converted(of: i32) -> i32 {
    let copy = of as i32;
    copy = 3;
    copy
}

fn both(first: i32, second: i32) -> i32 {
    let first_copy = second;
    let second_copy = first;
    first_copy = 1;
    second = 2;
    second_copy = 3;
    first = 4;
    first_copy + second_copy
}

trait Counted {
    fn next(self) -> i32;
}

impl Counted for i32 {
    fn next(self) -> i32 {
        let copy = self;
        copy = 3;
        copy
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
