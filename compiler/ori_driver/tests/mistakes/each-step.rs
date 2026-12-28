//! Something for each step of the front end to find: names, lints on the syntax, macros, types, unsafe code and values.
#![no_std]
#![no_main]

use core::mem;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

macro_rules! wrong {
    ($value:expr) => {
        $value + true
    };
}

unsafe fn careful(value: i32) -> i32 {
    value
}

fn twice(n: i32) -> u8 {
    if (n > 0) {}
    wrong!(n);
    n
}

fn no_value() -> i32 {
    let x: i32;
    x
}

fn both(n: i32) -> i32 {
    let x = 1;
    x = careful(n);
    x
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    both(3)
}
