//! A type of a library that has an enum with a computed value for each alignment in it. A lint wants to know how large
//! the type is that a function gives the address of.
#![no_std]
#![no_main]
#![allow(unused)]

use core::alloc::Layout;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn layout(of: *const Layout) -> *const Layout {
    of
}

//~ enums with values that have to be computed
