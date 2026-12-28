//! Mistakes that only show where a program runs, in a program without wrong types.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

unsafe fn careful(value: i32) -> i32 {
    value
}

fn NeverCalled() -> i32 {
    let x: i32;
    careful(x)
}

fn twice() {
    let x = 1;
    x = 2;
    careful(3);
    x = 4;
    let too_large: u8 = 256;
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    let x: i32;
    x
}
