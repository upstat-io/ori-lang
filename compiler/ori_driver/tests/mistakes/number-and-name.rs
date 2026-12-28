//! A function of a library has a number or a name of its own there. With such a mistake nobody looks at the libraries.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[link(name = "c")]
unsafe extern "C" {
    #[link_name = "abs"]
    #[link_ordinal(3)]
    safe fn distance(of: i32) -> i32;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    distance(-1) - 1
}
