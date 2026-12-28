//! What the parser finds.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn missing_semicolon() {
    let x = 1
    let y = 2;
}

fn wrong_keyword() {
    let mut mut x = 1;
}

fn main() -> i32 {
    3 +
}
