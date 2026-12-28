//! Tokens that there are none of.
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

fn unknown(a: i32) -> i32 {
    let _b = `a`;
    let _d = “a”;
    macro_rules! nothing { ($($what:tt)*) => {} }
    nothing! { a \ 2 };
    a − 1
}

fn prefixes(a: i32) -> i32 {
    macro_rules! nothing { ($($what:tt)*) => {} }
    nothing! { bad"string }" rust#name k#fn { bad'c' } };
    nothing! { ##"guarded }"## #"string }"# };
    nothing! { r##"raw }"# with too few of them }"## r#"raw"## };
    a
}

fn numbers(a: i32) -> i32 {
    let b = 0b + 0x + 0o;
    let c = 0b12 + 0o78 + 1e + 1.0e+;
    let d = 0b1.5;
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
