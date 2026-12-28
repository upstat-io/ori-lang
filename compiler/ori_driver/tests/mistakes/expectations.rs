//! Lints that a program expects, and that find nothing.
#![no_std]
#![no_main]
#![deny(unfulfilled_lint_expectations)]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[expect(unused_must_use, reason = "it was there once")]
fn nothing_unused() -> i32 {
    1
}

#[expect(dead_code, non_snake_case)]
fn one_of_two() {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    #[expect(unused_parens)]
    let sum = 1 + 2;
    nothing_unused() + sum
}
