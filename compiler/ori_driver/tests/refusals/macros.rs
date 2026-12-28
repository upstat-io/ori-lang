//! Code that a macro of the library has written is called by the name of that macro. The program does not know the rest.
#![no_std]
#![no_main]
#![allow(unreachable_code, unused)]

#[link(name = "c")]
unsafe extern "C" {}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[derive(Debug)] //~ `#[derive(Debug)]`
struct Shown;

#[derive(Clone, Copy, PartialEq)] //~ `#[derive(Clone)]`
struct Copied;

fn stops(of: i32) -> i32 {
    if of > 5 {
        panic!() //~ `panic!`
    }
    if of > 4 {
        core::panic!("{}", of) //~ `core::panic!`
    }
    if of > 3 {
        todo!() //~ `todo!`
    }
    if of > 2 {
        unreachable!("never") //~ `unreachable!`
    }
    of
}

fn checks(of: i32) {
    assert!(of > 1); //~ `assert!`
    assert_eq!(of, 1, "more than one"); //~ `assert_eq!`
    debug_assert!(1.5 < 2.5); //~ `debug_assert!` | floating-point numbers | floating-point numbers
}

/// The macro of the program calls one of the library.
macro_rules! small {
    ($number:expr) => {
        matches!($number, 0 | 1) //~ `matches!`
    };
}

fn asks(of: i32) -> bool {
    small!(of)
}

/// What a macro of the program writes is part of the program.
macro_rules! pair {
    () => {
        (1, 2) //~ tuples
    };
}

fn writes() {
    pair!();
}

#[unsafe(no_mangle)]
extern "C" fn main() -> i32 {
    0
}
