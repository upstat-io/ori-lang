//! Wrong types in what macros turn into, and what they warn of.
#![warn(unused_macro_rules)]
#![no_std]
#![no_main]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

macro_rules! sum {
    ($one:expr) => { $one };
    ($one:expr, $($more:expr),+) => { $one + sum!($($more),+) };
    (never $one:expr) => { $one };
}

macro_rules! never_called {
    () => { 1 };
}

macro_rules! with_semicolon {
    ($one:expr) => { $one; };
}

macro_rules! is_yes {
    ($value:expr) => { let _: bool = $value; };
}

macro_rules! is_letter {
    ($value:expr) => { let _: char = $value; };
}

macro_rules! is_both {
    ($value:expr) => {
        is_yes!($value);
        is_letter!($value);
    };
}

macro_rules! functions {
    ($($name:ident)*) => {
        $( fn $name() -> bool { 1i32 + 'a' } )*
    };
}

functions!(first second);

fn types() {
    is_both!(9u8);
    is_both!({ let ten = 10; ten });
    is_yes!(sum!(1u16, 2u16));
    let twice = 11;
    is_letter!(twice);
}

fn semicolon() -> i32 {
    let six = with_semicolon!(6);
    six
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    types();
    semicolon() + first() + second()
}
