//! Where a type does not exist, everything else that is wrong is said all the same.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

trait Made {
    fn new(of: u32) -> Self;
}

impl Made for u8 {
    fn new(of: Nothing) -> u8 {
        1
    }
}

fn second_value() {
    let a = 1;
    a = 2;
    u8::new(0);
}

fn no_value(c: bool) -> i32 {
    let a: i32;
    u8::new(0);
    if c {
        a = 1;
    }
    a
}

fn wrong_argument(of: Nothing) -> i32 {
    let a = 1;
    a = 2;
    a
}

fn calls() -> i32 {
    let a;
    a = 1;
    a = wrong_argument(1);
    a
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
