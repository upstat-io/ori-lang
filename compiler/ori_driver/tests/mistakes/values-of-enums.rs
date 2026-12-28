//! What is wrong with the values of an enum.
#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

pub enum Twice {
    First = 1,
    Second = 1,
}

pub enum TwiceByCounting {
    Zero,
    One,
    Again = 0,
    Third,
}

#[repr(u8)]
pub enum TooMany {
    Last = 255,
    Beyond,
}

#[repr(i8)]
pub enum Negative {
    Least = -128,
    Greatest = 127,
    Beyond,
}

#[repr(u8)]
pub enum TooLarge {
    Zero = 256,
    One = -1,
}

pub enum NotANumber {
    Letter = 'a',
    Truth = true,
    Text = "3",
    Half = 0.5,
}
