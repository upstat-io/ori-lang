//! Values whose types have other names than what the source says.
#![no_std]
#![no_main]
#![allow(unused)]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn ranges() {
    1..2; //~ ranges
    1..=2; //~ ranges
    ..3; //~ ranges
    ..; //~ ranges
}

fn closures() -> u8 {
    let same = |number: u8| number; //~ closures
    same(3)
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
