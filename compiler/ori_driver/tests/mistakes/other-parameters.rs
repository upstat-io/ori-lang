//! Methods that are not generic over the same things as those of their traits.
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

trait Generic {
    fn over_a_type<T: Default>(of: u8) -> i32;
    fn over_a_number<const N: usize>(of: u8) -> i32;
    fn over_lifetimes<'a, 'b: 'a>(of: u8) -> i32
    where
        &'a u8: Copy;
    fn over_nothing(of: u8) -> i32;
}

impl Generic for u8 {
    fn over_a_type(of: u8) -> i32 {
        of as i32
    }

    fn over_a_number(of: u8) -> i32 {
        of as i32
    }

    fn over_lifetimes(of: u8) -> i32 {
        of as i32
    }

    fn over_nothing<'a, 'b: 'a>(of: u8) -> i32
    where
        &'b u8: Copy,
    {
        of as i32
    }
}

/// What else is wrong is found too.
fn uses_them() -> i32 {
    let unset: i32;
    <u8 as Generic>::over_a_type::<u8>(1)
        + <u8 as Generic>::over_a_number::<2>(3)
        + <u8 as Generic>::over_lifetimes(4)
        + <u8 as Generic>::over_nothing(5)
        + unset
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    uses_them()
}
