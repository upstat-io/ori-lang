//! A brace that nothing closes. Where the lines begin shows which one it is.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn before(a: i32) -> i32 {
    if a > 1 {
        return 2;
    }
    { a }
}

fn open(a: i32) -> i32 {
    if a > 1 {
        loop {
            break 3;
    }
    a
}

mod behind {
    pub fn first() -> i32 {
        { 1 }
    }

    pub fn second() -> i32 {
        loop {
            break 2;
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    before(behind::first() + behind::second())
}
