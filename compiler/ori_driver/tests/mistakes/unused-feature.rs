//! A feature that the crate asks for and does not use.
#![feature(never_type)]
#![feature(if_let_guard, let_chains)]
#![deny(unused_features)]
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[link(name = "c")]
unsafe extern "C" {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
