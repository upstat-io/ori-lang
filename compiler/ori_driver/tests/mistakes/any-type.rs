//! `impl Trait` where nobody can choose a type for it.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn of_a_variable() {
    let held: impl Copy = 1;
}

fn inside_of_another_type() {
    let held: (u8, *const impl Copy) = (1, &2);
}

fn beside_a_macro() {
    macro_rules! number {
        () => {
            3
        };
    }
    let held: impl Copy = number!();
}

fn of_an_argument(function: fn(impl Copy)) {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
