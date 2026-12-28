//! What the front end warns of, together with an error so that nothing is built.
#![no_std]
#![no_main]
#![warn(unreachable_pub)]

use core::mem;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn never_called() {}

#[must_use]
fn important() -> i32 {
    1
}

pub fn BadName() {
    important();
    let too_large: u8 = 256;
    if (true) {}
    loop {
        break;
        important();
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    BadName();
    0
}
