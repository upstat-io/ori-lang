//! What happens in it belongs to somebody else, so the front end asks for more than its type.
#![no_std]
#![no_main]
#![allow(unused)]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn later() {
    async || 3; //~ `async` closure bodies
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
