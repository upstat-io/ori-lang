//! A library whose functions have numbers can only be one of Windows. That is said behind all that is wrong with the
//! code itself.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[link(name = "c")]
unsafe extern "C" {
    #[link_ordinal(3)]
    safe fn abs(of: i32) -> i32;
}

fn never_used() {}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    abs(-1) - 1
}
