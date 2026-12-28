//! Characters that do not end, or are none.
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

fn characters(a: u8) -> u8 {
    let b = '';
    let c = 'ab';
    let d = '\q';
    let e = b'ü';
    let f = '
';
    let g = 'a;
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
