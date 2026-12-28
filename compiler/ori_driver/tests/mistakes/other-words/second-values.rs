//! Variables that are given a second value where several places can have given them the first one. Both compilers show one
//! of these places.
#![no_std]
#![no_main]
#![allow(warnings)]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn in_a_condition(c: bool) {
    let x;
    if c {
        return;
    }
    if c || c {
        x = 11;
    } else if {
        x = 2;
        c
    } {
    }
    x = 3;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
