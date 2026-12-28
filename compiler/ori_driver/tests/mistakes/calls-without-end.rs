//! Macros whose results call them again and again, once and several times each.
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

macro_rules! again {
    ($($count:tt)*) => { again!($($count)* 1) };
}

macro_rules! more_and_more {
    ($value:expr) => { more_and_more!($value) + more_and_more!($value) + more_and_more!($value) };
}

fn once() -> i32 {
    again!()
}

fn several_times() -> i32 {
    more_and_more!(1)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    once() + several_times()
}
