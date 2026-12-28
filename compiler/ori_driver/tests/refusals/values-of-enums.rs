//! Values of enums that are more than a literal.
#![no_std]
#![no_main]
#![allow(unused)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

enum Computed {
    One = 1 << 0, //~ constants that have to be computed
    Two = 1 << 1, //~ constants that have to be computed
    Next,
}

enum InBraces {
    Three = { { 3 } },
    Four = { let five = 5; 4 }, //~ constants that have to be computed
    Six = unsafe { 6 }, //~ constants that have to be computed
    Seven = { 5; 7 }, //~ constants that have to be computed
}
