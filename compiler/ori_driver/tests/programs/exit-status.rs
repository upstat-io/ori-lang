//! The smallest program with a result: numbers, one call, and a status that the shell can see.
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {
    safe fn abort() -> !;
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    abort()
}

#[unsafe(no_mangle)]
extern "C" fn rust_eh_personality() {}

fn square(x: i32) -> i32 {
    x * x
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    square(6) + 6
}
