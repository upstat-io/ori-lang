//! Numbers with types that there are none of.
#![no_std]
#![no_main]
#![allow(unused_braces)]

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

fn numbers(a: i32) -> i32 {
    let b = 1u7 + 2_x + 3i;
    let c = 0xffz + 0b1_i33;
    let d = 0b1f32;
    let e = 1.5f7 + 2.0u8;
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
