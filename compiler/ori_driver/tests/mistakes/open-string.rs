//! A string that does not end where its line does, so that all that follows is turned inside out.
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
    macro_rules! nothing { ($($what:tt)*) => {} }
    nothing! { "it begins here };
    nothing! { "and this looks like another one" }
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
